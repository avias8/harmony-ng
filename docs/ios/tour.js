// All downloads, screenshots and support links also work without JavaScript.
const tour = document.querySelector('.walk');
const steps = [...tour.querySelectorAll('.step')];
const shot = tour.querySelector('.shot img');
const previous = tour.querySelector('.previous');
const next = tour.querySelector('.next');
const caption = document.createElement('p');
caption.className = 'mobile-caption';
tour.querySelector('.preview').append(caption);
let selected = 0;

function showStep(index) {
  selected = (index + steps.length) % steps.length;
  const item = steps[selected];
  for (const step of steps) {
    if (step === item) step.setAttribute('aria-current', 'step');
    else step.removeAttribute('aria-current');
  }

  const uri = item.getAttribute('href');
  for (const link of tour.querySelectorAll('[data-image]')) link.href = uri;
  shot.width = Number(item.dataset.width);
  shot.height = Number(item.dataset.height);
  shot.alt = item.dataset.alt;
  if (shot.getAttribute('src') !== uri) shot.src = uri;
  const title = item.querySelector('strong').textContent;
  tour.querySelector('.position').textContent = (selected + 1) + ' of ' + steps.length + ' · ' + title;
  caption.textContent = item.querySelector('.step-text span').textContent;
}

function modified(event) {
  return event.altKey || event.ctrlKey || event.shiftKey || event.metaKey || event.button !== 0;
}

steps.forEach((step, index) => {
  step.addEventListener('click', event => {
    if (modified(event)) return;
    event.preventDefault();
    showStep(index);
  });
});
previous.hidden = next.hidden = false;
previous.addEventListener('click', () => showStep(selected - 1));
next.addEventListener('click', () => showStep(selected + 1));
tour.addEventListener('keydown', event => {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  if (!['ArrowRight', 'ArrowLeft'].includes(event.key)) return;
  event.preventDefault();
  showStep(selected + (event.key === 'ArrowRight' ? 1 : -1));
  if (event.target.closest('.step')) steps[selected].focus({ preventScroll: true });
});
showStep(0);

// Retain ordinary image links on clients without native modal support.
const viewer = document.getElementById('viewer');
if (typeof viewer.showModal === 'function') {
  const holder = viewer.querySelector('.viewer-body');
  for (const link of document.querySelectorAll('[data-image]')) {
    link.addEventListener('click', event => {
      if (modified(event)) return;
      event.preventDefault();
      const image = new Image();
      image.src = link.href;
      image.alt = (link.querySelector('img') || shot).alt;
      viewer.querySelector('.original').href = link.href;
      holder.replaceChildren(image);
      viewer.showModal();
    });
  }
  viewer.querySelector('.close').addEventListener('click', () => viewer.close());
  viewer.addEventListener('click', event => {
    if (event.target === viewer) viewer.close();
  });
  viewer.addEventListener('close', () => holder.replaceChildren());
}

const copy = document.querySelector('.copy');
if (navigator.clipboard && navigator.clipboard.writeText) {
  copy.hidden = false;
  copy.addEventListener('click', async () => {
    const source = document.getElementById('source-url');
    const status = document.getElementById('copy-status');
    try {
      await navigator.clipboard.writeText(source.href);
      copy.querySelector('span').textContent = 'Copied';
      status.textContent = 'AltStore source URL copied.';
    } catch {
      copy.querySelector('span').textContent = 'Copy URL';
      source.textContent = source.href;
      status.textContent = 'Use the AltStore source link to copy its address.';
      source.focus();
    }
  });
}
