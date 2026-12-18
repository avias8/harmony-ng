
module(..., package.seeall)

local STAGE = __STAGE_JSON__
local RESULT = STAGE .. "/result.json"
local moduleObj

local function new(self)
  local obj = {}
  setmetatable(obj, self)
  self.__index = self
  return obj
end

function instance(self)
  if not moduleObj then
    moduleObj = new(self)
  end
  return moduleObj
end

local function shellQuote(s)
  return "'" .. string.gsub(s, "'", "'\\''") .. "'"
end

local function dirname(path)
  return string.match(path, "^(.*)/[^/]+$") or "/"
end

local function mkdirp(path)
  os.execute("mkdir -p " .. shellQuote(path))
end

local function readAll(path)
  local f, err = io.open(path, "rb")
  if not f then error("read failed " .. path .. ": " .. tostring(err)) end
  local data = f:read("*a") or ""
  f:close()
  return data
end

local function writeAll(path, data)
  mkdirp(dirname(path))
  local f, err = io.open(path, "wb")
  if not f then error("write failed " .. path .. ": " .. tostring(err)) end
  f:write(data or "")
  f:close()
end

local function hexdecode(data)
  return (data or ""):gsub("..", function(cc)
    return string.char(tonumber(cc, 16))
  end)
end

local function saveResult(ok, errMsg)
  local escaped = string.gsub(tostring(errMsg or ""), '[\\"\n\r]', " ")
  local body = string.format('{"ok":%s,"updatedAt":%d,"error":"%s"}', ok and "true" or "false", os.time(), escaped)
  writeAll(RESULT, body)
end

local function install()
  local manifest = assert(loadfile(STAGE .. "/manifest.lua"))()
  local installed = {}

  for _, file in ipairs(manifest.files or {}) do
    local parts = {}
    for i = 1, tonumber(file.chunks or 0) do
      table.insert(parts, readAll(STAGE .. "/chunks/" .. file.id .. "." .. tostring(i)))
    end
    local data = hexdecode(table.concat(parts, ""))
    if tonumber(file.bytes or 0) ~= #data then
      error("size mismatch for " .. file.path .. ": got " .. tostring(#data))
    end
    if file.optional then
      local ok = pcall(writeAll, file.path, data)
      if ok then
        if file.mode and string.match(file.mode, "^[0-7][0-7][0-7]$") then
          os.execute("chmod " .. file.mode .. " " .. shellQuote(file.path))
        end
        table.insert(installed, file.path)
      end
    else
      writeAll(file.path, data)
      if file.mode and string.match(file.mode, "^[0-7][0-7][0-7]$") then
        os.execute("chmod " .. file.mode .. " " .. shellQuote(file.path))
      end
      table.insert(installed, file.path)
    end
  end

  for _, command in ipairs(manifest.commands or {}) do
    os.execute(command)
  end

  saveResult(true, "")
end

function discover(self)
  local ok, err = pcall(install)
  if not ok then
    saveResult(false, err)
    return {}
  end
  return {["rootssh"] = {id = "rootssh", type = "rootssh", name = "Root SSH"}}
end
