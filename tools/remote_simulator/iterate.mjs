#!/usr/bin/env node
// High-speed firmware UI iteration loop:
//   node iterate.mjs [build_id] [--out <OUT_DIR>] [--no-hotswap]
import fs from 'node:fs'
import net from 'node:net'
import { execFileSync } from 'node:child_process'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { createInterface } from 'node:readline'
import { Runtime } from './runtime.mjs'
import { sha, png } from './frame.mjs'

const here = import.meta.dirname
const buildsDir = join(here, 'builds')
const argv = process.argv.slice(2)
let buildId = null
let outBase = process.env.HNG_SIM_OUT || join(tmpdir(), 'hng-sim-loop')
let doHotSwap = true

for (let i = 0; i < argv.length; i++) {
  if (argv[i] === '--out' && argv[i + 1]) outBase = argv[++i]
  else if (argv[i] === '--no-hotswap') doHotSwap = false
  else if (!argv[i].startsWith('-') && !buildId) buildId = argv[i]
}

function nextBuildId() {
  let max = 0
  if (fs.existsSync(buildsDir)) {
    for (const name of fs.readdirSync(buildsDir)) {
      const m = /^ui-(\d+)$/.exec(name)
      if (m) max = Math.max(max, Number(m[1]))
    }
  }
  return 'ui-' + String(max + 1).padStart(2, '0')
}

function prevOutDir(current) {
  if (!fs.existsSync(outBase)) return null
  const dirs = fs
    .readdirSync(outBase, { withFileTypes: true })
    .filter((d) => d.isDirectory() && d.name !== current && fs.existsSync(join(outBase, d.name, 'report.json')))
    .map((d) => ({ name: d.name, mtime: fs.statSync(join(outBase, d.name, 'report.json')).mtimeMs }))
    .sort((a, b) => b.mtime - a.mtime)
  return dirs[0]?.name ?? null
}

function upscale2x(raw) {
  const out = Buffer.alloc(480 * 640 * 2)
  for (let y = 0; y < 320; y++) {
    const sy = y * 480
    const dy0 = y * 2 * 960
    const dy1 = dy0 + 960
    for (let x = 0; x < 240; x++) {
      const px = raw.readUInt16LE(sy + x * 2)
      out.writeUInt16LE(px, dy0 + x * 4)
      out.writeUInt16LE(px, dy0 + x * 4 + 2)
      out.writeUInt16LE(px, dy1 + x * 4)
      out.writeUInt16LE(px, dy1 + x * 4 + 2)
    }
  }
  return out
}

function makeContactSheet(frames) {
  const cols = 5,
    rows = Math.ceil(frames.length / cols)
  const gap = 4,
    w = cols * 240 + (cols + 1) * gap,
    h = rows * 320 + (rows + 1) * gap
  const canvas = Buffer.alloc(w * h * 2)
  for (let i = 0; i < canvas.length; i += 2) canvas.writeUInt16LE(0x0842, i)
  frames.forEach((raw, idx) => {
    const cx = gap + (idx % cols) * (240 + gap)
    const cy = gap + Math.floor(idx / cols) * (320 + gap)
    for (let y = 0; y < 320; y++) {
      raw.copy(canvas, ((cy + y) * w + cx) * 2, y * 480, y * 480 + 480)
    }
  })
  return { buffer: canvas, width: w, height: h }
}

function countDiffPixels(a, b) {
  let n = 0
  for (let i = 0; i < a.length; i += 2) {
    if (a.readUInt16LE(i) !== b.readUInt16LE(i)) n++
  }
  return n
}

const pipePath = (instance) =>
  process.platform === 'win32' ? '\\\\.\\pipe\\hng-sim-' + instance : join(tmpdir(), 'hng-sim-' + instance + '.sock')

async function hotSwapServer(id) {
  const infoPath = join(buildsDir, 'server.json')
  if (!fs.existsSync(infoPath)) return { swapped: 0, reason: 'no server.json' }
  const info = JSON.parse(fs.readFileSync(infoPath, 'utf8'))
  return await new Promise((resolve) => {
    const sock = net.connect(pipePath(info.instance))
    const timeout = setTimeout(() => {
      sock.destroy()
      resolve({ swapped: 0, reason: 'pipe timeout' })
    }, 8000)
    sock.on('error', (err) => {
      clearTimeout(timeout)
      resolve({ swapped: 0, reason: err.code || err.message })
    })
    sock.on('connect', async () => {
      const iter = createInterface({ input: sock })[Symbol.asyncIterator]()
      const rpc = async (op, args = {}) => {
        sock.write(JSON.stringify({ op, args }) + '\n')
        const line = await iter.next()
        if (line.done) throw Error('socket closed')
        return JSON.parse(line.value)
      }
      try {
        const list = await rpc('hng_sim_sessions')
        let swapped = 0
        for (const s of list.sessions ?? []) {
          const prevAct = s.activity
          const prevNP = s.now_playing
          await rpc('hng_sim_reset', { session_id: s.session_id, build_id: id })
          if (s.fixture === 'theatre' && prevAct && prevAct !== '-1') {
            const y = prevAct === '2' ? 64 : prevAct === '9' ? 118 : prevAct === '4' ? 172 : 64
            await rpc('hng_sim_input', {
              session_id: s.session_id,
              events: [
                { type: 'tap', x: 120, y },
                { type: 'tap', x: 120, y },
              ],
            })
            await rpc('hng_sim_advance', { session_id: s.session_id, until: 'idle', budget_ms: 2500 })
          }
          if (prevNP) {
            await rpc('hng_sim_inject', { session_id: s.session_id, change: { now_playing: prevNP } })
          }
          swapped++
        }
        clearTimeout(timeout)
        sock.end()
        resolve({ swapped, url: info.url })
      } catch (e) {
        clearTimeout(timeout)
        sock.destroy()
        resolve({ swapped: 0, reason: e.message })
      }
    })
  })
}

async function launchActivity(rt, model, options, actIdx, expectedId, np = null) {
  const s = await rt.run('iter', 'start', {
    build_id: buildId,
    model,
    fixture: 'theatre',
    seed: 20261219,
    clock_mode: 'manual',
    options: { layout: 'list', confirm: false, ...options },
  })
  if (s.error) throw Error(`start failed: ${s.error}`)
  const sid = s.session_id
  const y = 64 + actIdx * 54
  await rt.run('iter', 'input', { session_id: sid, events: { type: 'tap', x: 120, y } })
  const after = await rt.run('iter', 'advance', { session_id: sid, until: 'idle', budget_ms: 2500 })
  if (after.activity !== expectedId) {
    throw Error(`expected activity ${expectedId}, got '${after.activity}' (view=${after.view})`)
  }
  if (np) {
    await rt.run('iter', 'inject', { session_id: sid, change: { now_playing: np } })
  }
  return sid
}

const NP_SEVERANCE = {
  state: 'playing',
  device_id: '8',
  title: 'Severance',
  artist: "S2E4 · Woe's Hollow",
  app: 'Apple TV',
  elapsed_s: 1340,
  duration_s: 2940,
}
const NP_LOTR = {
  state: 'paused',
  device_id: '8',
  title: 'The Lord of the Rings: Fellowship',
  artist: 'Extended Edition',
  app: 'Apple TV',
  elapsed_s: 4812,
  duration_s: 13680,
}
const NP_DUNE = {
  state: 'paused',
  device_id: '8',
  title: 'Dune: Part Two',
  artist: 'Max',
  app: 'Max',
  elapsed_s: 3900,
  duration_s: 9960,
}
const NP_F1 = {
  state: 'loading',
  device_id: '8',
  title: 'Formula 1: Grand Prix',
  artist: 'Sky Sports F1',
  app: 'F1 TV',
  elapsed_s: 0,
  duration_s: 0,
}

buildId = buildId ?? nextBuildId()
const outDir = join(outBase, buildId)
fs.mkdirSync(outDir, { recursive: true })

const t0 = Date.now()
if (!fs.existsSync(join(buildsDir, buildId, 'manifest.json'))) {
  console.log(`[iterate] Building ${buildId}...`)
  execFileSync(process.execPath, [join(here, 'build.mjs'), join(here, '../..'), buildId], {
    stdio: 'inherit',
  })
} else {
  console.log(`[iterate] Build ${buildId} already exists; reusing immutable snapshot.`)
}
const buildMs = Date.now() - t0

const rt = new Runtime()
const cases = [
  ['01_theatre_light_large_playing', 'Ultimate', { theme: 'light', font: 'large' }, 0, '2', NP_SEVERANCE],
  ['02_theatre_light_large_long2line', 'Ultimate', { theme: 'light', font: 'large' }, 0, '2', NP_LOTR],
  ['03_theatre_light_large_idle', 'Ultimate', { theme: 'light', font: 'large' }, 0, '2', null],
  ['04_theatre_dark_playing', 'Elite', { theme: 'dark', font: 'normal' }, 0, '2', NP_SEVERANCE],
  ['05_theatre_dark_4devs_xlarge', 'Elite', { theme: 'dark', font: 'xlarge' }, 1, '9', NP_DUNE],
  ['06_theatre_original_playing', 'Elite', { theme: 'classic', font: 'normal' }, 0, '2', NP_SEVERANCE],
  ['07_theatre_dusk_loading', 'Ultimate', { theme: 'dusk', font: 'normal' }, 0, '2', NP_F1],
  ['08_controls_grid_light', 'Ultimate', { theme: 'light', font: 'large' }, 2, '4', { ...NP_SEVERANCE, state: 'paused' }],
  ['09_controls_grid_dark', 'Elite', { theme: 'dark', font: 'normal' }, 2, '4', NP_SEVERANCE],
]

const prevId = prevOutDir(buildId)
const prevReport = prevId ? JSON.parse(fs.readFileSync(join(outBase, prevId, 'report.json'), 'utf8')) : null
const results = []
const rawFrames = []
const hitTests = []
let raw10 = null
let diffPx10 = null

for (const [name, model, opts, actIdx, actId, np] of cases) {
  const sid = await launchActivity(rt, model, opts, actIdx, actId, np)
  const home = rt.homes.get(sid)
  const raw = home.f.raw()
  rawFrames.push(raw)
  fs.writeFileSync(join(outDir, name + '.png'), png(upscale2x(raw), 1, 480, 640))
  fs.writeFileSync(join(outDir, name + '.rgb565'), raw)
  let diffPx = null
  if (prevId && fs.existsSync(join(outBase, prevId, name + '.rgb565'))) {
    diffPx = countDiffPixels(fs.readFileSync(join(outBase, prevId, name + '.rgb565')), raw)
  }
  results.push({ name, model, theme: opts.theme, font: opts.font, raw_sha256: sha(raw), diff_vs_prev: diffPx })

  // Automated REAL touch hit-testing on all 3 Hero device rows in Playing (01) and Idle (03) modes!
  if (name === '01_theatre_light_large_playing' || name === '03_theatre_light_large_idle') {
    const rowH = name === '01_theatre_light_large_playing' ? 34 : 40
    const ry0 = 306 - 8 - 3 * rowH
    for (const [devIdx, devName] of [
      [0, 'BenQ Projector'],
      [1, 'Apple TV (network)'],
      [2, 'Reciever'],
    ]) {
      const cy = Math.round(ry0 + devIdx * rowH + rowH / 2)
      await rt.run('iter', 'input', { session_id: sid, events: { type: 'tap', x: 120, y: cy } })
      const browsed = await rt.run('iter', 'advance', { session_id: sid, until: 'idle', budget_ms: 800 })
      const pass = browsed.view === 'devices' && browsed.device === devIdx
      hitTests.push({ screen: name, devIdx, devName, y: cy, view: browsed.view, device: browsed.device, pass })
      if (name === '01_theatre_light_large_playing' && devIdx === 1 && pass) {
        raw10 = home.f.raw()
        fs.writeFileSync(join(outDir, '10_device_browser_light.png'), png(upscale2x(raw10), 1, 480, 640))
        fs.writeFileSync(join(outDir, '10_device_browser_light.rgb565'), raw10)
        if (prevId && fs.existsSync(join(outBase, prevId, '10_device_browser_light.rgb565'))) {
          diffPx10 = countDiffPixels(
            fs.readFileSync(join(outBase, prevId, '10_device_browser_light.rgb565')),
            raw10,
          )
        }
      }
      await rt.run('iter', 'input', { session_id: sid, events: { type: 'key', key: 'Back' } })
      await rt.run('iter', 'advance', { session_id: sid, until: 'idle', budget_ms: 800 })
    }
  }
  await rt.run('iter', 'close', { session_id: sid })
}

if (raw10) {
  rawFrames.push(raw10)
  results.push({
    name: '10_device_browser_light',
    model: 'Ultimate',
    theme: 'light',
    font: 'large',
    raw_sha256: sha(raw10),
    diff_vs_prev: diffPx10,
  })
}

const sheet = makeContactSheet(rawFrames)
fs.writeFileSync(join(outDir, 'contact_sheet.png'), png(sheet.buffer, 1, sheet.width, sheet.height))

const failedHits = hitTests.filter((h) => !h.pass)
let hotSwap = null
if (doHotSwap) hotSwap = await hotSwapServer(buildId)

const report = {
  build_id: buildId,
  prev_build: prevId,
  build_ms: buildMs,
  out_dir: outDir,
  contact_sheet: join(outDir, 'contact_sheet.png'),
  hit_tests_passed: failedHits.length === 0,
  hit_tests: hitTests,
  hot_swap: hotSwap,
  screens: results,
}
fs.writeFileSync(join(outDir, 'report.json'), JSON.stringify(report, null, 2))
console.log(JSON.stringify({ build_id: buildId, build_ms: buildMs, prev_build: prevId, hit_tests_passed: report.hit_tests_passed, hot_swap: hotSwap, out_dir: outDir }, null, 2))
if (failedHits.length > 0) {
  console.error('HIT TEST FAILURES:', failedHits)
  process.exit(1)
}
