import { SlidePlayer } from "/player/player.mjs";
import { firstVisibleSlideIndex, sequentialSlideIndex } from "/player/navigation.mjs";

let state = null;
let stateRequest = null;
let current = 0;
let showBoxes = false;

let inspecting = false;
let selected = null;
let presenting = false;
let timerElapsed = 0;
let timerStarted = null;
const collapsedSections = new Set();
const ui = id => document.getElementById(id);

const thumbsEl = document.getElementById('thumbs');
const frameEl = document.getElementById('slideFrame');
const titleEl = document.getElementById('deckTitle');
const buildTimeEl = document.getElementById('buildTime');
const diagToggleEl = document.getElementById('diagToggle');
const diagDrawerEl = document.getElementById('diagDrawer');
const boxToggleEl = document.getElementById('boxToggle');
const errorBannerEl = document.getElementById('errorBanner');
const exportPptxEl = document.getElementById('exportPptx');
const counterEl = document.getElementById('slideCounter');
const notesBarEl = document.getElementById('notesBar');
const statusDotEl = document.getElementById('statusDot');

const player = new SlidePlayer(ui('presentCurrent'), {
  settings: index => state?.slides[index]?.playback,
  links: index => state?.slides[index]?.links,
  layer: index => createSvgImg(state.slides[index].svg),
  async prepare(revision, index, mode) {
    const response = await fetch(`/api/playback/${revision}/${index}/${mode}`);
    if (response.status === 409) {
      await refreshState();
      if (state?.revision === revision) throw new Error('The preview revision could not be refreshed.');
      return null;
    }
    if (!response.ok) throw new Error(await response.text());
    return response.json();
  },
  advance: index => gotoSlide(index, true),
  backward: index => gotoSlide(index),
  sequential: (index, direction) => sequentialSlideIndex(state?.slides || [], index, direction),
  onError: () => {
    ui('playbackNotice').hidden = false;
    ui('playbackNotice').textContent = 'Slide playback unavailable.';
  },
});
ui('presentCurrent').addEventListener('click', event => player.click(event));

function escapeHtml(str) {
  return String(str)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function svgImgUrl(svg) {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function createSvgImg(svg) {
  const img = document.createElement('img');
  img.alt = '';
  img.draggable = false;
  img.src = svgImgUrl(svg);
  return img;
}

function renderThumbs() {
  if (!state) return;
  const slides = state.slides || [];
  thumbsEl.style.setProperty('--slide-aspect', `${state.width_pt} / ${state.height_pt}`);

  if (slides.length === 0) {
    thumbsEl.innerHTML = '';
    return;
  }

  const thumbnail = (slide, idx) => {
    const title = slide.name ? escapeHtml(slide.name) : `Slide ${idx + 1}`;
    return `
      <button class="thumb-item" data-idx="${idx}" type="button">
        <span class="thumb-preview"><img src="${svgImgUrl(slide.svg)}" alt="" draggable="false" /></span>
        <span class="thumb-meta">
          <span class="thumb-num">${idx + 1}</span>
          <span class="thumb-name">${title}</span>
        </span>
      </button>
    `;
  };
  let cursor = 0;
  const groupHtml = [];
  (state.sections || []).forEach((section, index) => {
    const first = section.start_slide;
    const end = first + section.slide_count;
    groupHtml.push(...slides.slice(cursor, first).map((slide, i) => thumbnail(slide, cursor + i)));
    groupHtml.push(`<details class="section" data-section="${index}" ${collapsedSections.has(index) ? '' : 'open'}>
      <summary>${escapeHtml(section.name)}</summary>
      ${slides.slice(first, end).map((slide, i) => thumbnail(slide, first + i)).join('')}
    </details>`);
    cursor = end;
  });
  groupHtml.push(...slides.slice(cursor).map((slide, i) => thumbnail(slide, cursor + i)));
  thumbsEl.innerHTML = groupHtml.join('');
  thumbsEl.querySelectorAll('details').forEach(details => {
    details.ontoggle = () => {
      const index = Number(details.dataset.section);
      if (details.open) collapsedSections.delete(index);
      else collapsedSections.add(index);
    };
  });
  thumbsEl.querySelectorAll('.thumb-item').forEach(el => {
    el.onclick = () => gotoSlide(Number(el.dataset.idx));
  });
}

function gotoSlide(index, forward = false) {
  if (index < 0 || index >= (state?.slides.length || 0)) return;
  current = index;
  selected = null;
  renderStage(forward);
}

function browseSequentially(direction) {
  const next = sequentialSlideIndex(state?.slides || [], current, direction);
  if (next !== null) gotoSlide(next, direction > 0);
}

function renderStage(forward = false) {
  if (!state) return;
  const slides = state.slides || [];
  if (slides.length === 0) {
    frameEl.innerHTML = '';
    counterEl.textContent = '0 / 0';
    notesBarEl.textContent = '';
    return;
  }
  if (current >= slides.length) current = slides.length - 1;
  if (current < 0) current = 0;

  const s = slides[current];
  frameEl.style.aspectRatio = `${state.width_pt} / ${state.height_pt}`;
  frameEl.classList.toggle('inspecting', inspecting);
  frameEl.replaceChildren(createSvgImg(showBoxes ? s.svg_boxes : s.svg));
  renderInspector(s);
  const nextIndex = sequentialSlideIndex(slides, current, 1);
  if (presenting) renderPresenter(s, nextIndex === null ? null : slides[nextIndex], forward);
  counterEl.textContent = `${current + 1} / ${slides.length}`;
  notesBarEl.textContent = s.notes ? `Notes: ${s.notes}` : (s.name || '');

  thumbsEl.querySelectorAll('.thumb-item').forEach(el => {
    const isActive = Number(el.dataset.idx) === current;
    el.setAttribute('aria-current', isActive ? 'true' : 'false');
    el.classList.toggle('active', isActive);
    if (isActive) {
      el.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }
  });
}

function renderInspector(slide) {
  ui('inspector').hidden = !inspecting;
  if (!inspecting) return;
  const object = slide.objects?.[selected];
  ui('objectName').textContent = object ? `<${object.tag}>${object.id ? ' #' + object.id : ''}` : 'Select an object on the slide';
  ui('objectSource').textContent = object
    ? (object.span && object.source_file ? `${object.source_file}:${object.span.line}:${object.span.col}` : 'Source location unavailable')
    : '';
  ui('objectBounds').textContent = '';
  ui('objectStyle').textContent = '';
  if (!object) return;

  const {x, y, width, height} = object.bounds;
  ui('objectBounds').textContent = `${width.toFixed(1)} × ${height.toFixed(1)} pt at (${x.toFixed(1)}, ${y.toFixed(1)})`;
  ui('objectStyle').textContent = Object.entries(object.style).filter(([, v]) => v !== null)
    .map(([key, value]) => `${key.replaceAll('_', '-')}: ${typeof value === 'string' ? value : JSON.stringify(value)}`).join('\n');
  const box = document.createElement('div');
  box.className = 'selection';
  box.style.left = `${100 * x / state.width_pt}%`;
  box.style.top = `${100 * y / state.height_pt}%`;
  box.style.width = `${100 * width / state.width_pt}%`;
  box.style.height = `${100 * height / state.height_pt}%`;
  frameEl.append(box);
}

frameEl.onclick = event => {
  if (!inspecting || !state?.slides[current]) return;
  event.preventDefault();
  const rect = frameEl.getBoundingClientRect();
  const x = (event.clientX - rect.left) * state.width_pt / rect.width;
  const y = (event.clientY - rect.top) * state.height_pt / rect.height;
  const objects = state.slides[current].objects || [];
  const match = objects.findLastIndex(({bounds: b}) =>
    x >= b.x && x <= b.x + b.width && y >= b.y && y <= b.y + b.height);
  selected = match < 0 ? null : match;
  renderStage();
};

function setInspect(on) {
  inspecting = on;
  ui('inspectToggle').classList.toggle('active', on);
  ui('inspectToggle').setAttribute('aria-pressed', String(on));
}

function selectDiagnostic(index) {
  const diagnostic = state.diagnostics[index];
  if (!diagnostic?.slide) return;
  gotoSlide(diagnostic.slide - 1);
  const objects = state.slides[current].objects || [];
  const matches = objects.map((object, i) => ({object, i})).filter(({object}) =>
    diagnostic.node_id ? object.id === diagnostic.node_id : diagnostic.span && object.span &&
      diagnostic.span.line === object.span.line && diagnostic.span.col === object.span.col);
  selected = matches.length === 1 ? matches[0].i : null;
  setInspect(true);
  renderStage();
}

function renderPresenter(slide, next, forward) {
  const aspect = `${state.width_pt} / ${state.height_pt}`;
  ui('presentCurrent').style.aspectRatio = aspect;
  ui('presentNext').style.aspectRatio = aspect;
  if (state.error) {
    player.stop();
    ui('presentCurrent').replaceChildren(createSvgImg(slide.svg));
  } else {
    player.setDeck(state.revision, state.slides.length);
    void player.show(current, forward);
  }
  if (next) {
    ui('presentNext').replaceChildren(createSvgImg(next.svg));
  } else {
    ui('presentNext').replaceChildren();
  }
  ui('presentNext').hidden = !next;
  ui('presentNotes').textContent = slide.notes || 'No speaker notes';
}

function setPresenter(on) {
  presenting = on;
  if (!on) player.stop();
  ui('playbackNotice').hidden = true;
  ui('presenter').classList.toggle('open', on);
  document.querySelector('.app').classList.toggle('presenting', on);
  ui('presentToggle').textContent = on ? 'Exit presenter' : 'Present';
  ui('presentToggle').setAttribute('aria-pressed', String(on));
  renderStage();
}

function updateTimer() {
  const running = timerStarted === null ? 0 : performance.now() - timerStarted;
  const seconds = Math.floor((timerElapsed + running) / 1000);
  ui('timer').textContent = [Math.floor(seconds / 60), seconds % 60]
    .map(value => String(value).padStart(2, '0')).join(':');
}

ui('timerToggle').onclick = () => {
  if (timerStarted === null) {
    timerStarted = performance.now();
    ui('timerToggle').textContent = 'Pause';
  } else {
    timerElapsed += performance.now() - timerStarted;
    timerStarted = null;
    ui('timerToggle').textContent = 'Resume';
  }
  updateTimer();
};
ui('timerReset').onclick = () => {
  timerElapsed = 0;
  timerStarted = null;
  ui('timerToggle').textContent = 'Start';
  updateTimer();
};
setInterval(updateTimer, 250);

function render() {
  if (!state) return;
  titleEl.textContent = state.title || 'Untitled Deck';
  buildTimeEl.textContent = `${state.build_ms.toFixed(1)} ms`;

  if (state.error) {
    errorBannerEl.style.display = 'block';
    errorBannerEl.textContent = state.error;
    exportPptxEl.removeAttribute('href');
    exportPptxEl.setAttribute('aria-disabled', 'true');
  } else {
    errorBannerEl.style.display = 'none';
    exportPptxEl.href = '/api/download.pptx';
    exportPptxEl.removeAttribute('aria-disabled');
  }

  const diags = state.diagnostics || [];
  diagToggleEl.textContent = `${diags.length} warning${diags.length === 1 ? '' : 's'}`;
  diagToggleEl.className = `pill ${diags.length ? 'warn' : 'ok'}`;
  diagDrawerEl.innerHTML = diags.map((d, i) => {
    const loc = d.slide ? `slide ${d.slide}` : 'deck';
    const message = `[${loc}] ${escapeHtml(d.message)}`;
    return d.slide
      ? `<button class="diag-item" data-index="${i}">${message}</button>`
      : `<div class="diag-item">${message}</div>`;
  }).join('');
  diagDrawerEl.querySelectorAll('button').forEach(button => {
    button.onclick = () => selectDiagnostic(Number(button.dataset.index));
  });

  renderThumbs();
  renderStage();
}

function applyState(next) {
  if (state && next.revision === state.revision && next.error === state.error) return;
  const initial = state === null;
  state = next;
  if (initial) current = firstVisibleSlideIndex(state.slides || []);
  ui('playbackNotice').hidden = true;
  selected = null;
  render();
}

boxToggleEl.onclick = () => {
  showBoxes = !showBoxes;
  boxToggleEl.classList.toggle('active', showBoxes);
  renderStage();
};
diagToggleEl.onclick = () => diagDrawerEl.classList.toggle('open');
ui('prevBtn').onclick = () => presenting ? player.backward() : browseSequentially(-1);
ui('nextBtn').onclick = () => presenting ? player.forward() : browseSequentially(1);
ui('inspectToggle').onclick = () => { setInspect(!inspecting); renderStage(); };
ui('presentToggle').onclick = () => setPresenter(!presenting);

window.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowRight' || (e.key === ' ' && !e.target.closest?.('button, a, summary'))) {
    e.preventDefault();
    if (presenting) player.forward();
    else browseSequentially(1);
  } else if (e.key === 'ArrowLeft') {
    e.preventDefault();
    if (presenting) player.backward();
    else browseSequentially(-1);
  } else if (e.key === 'Escape' && presenting) {
    setPresenter(false);
  } else if (e.key === 'b' || e.key === 'B') {
    boxToggleEl.click();
  }
});

function refreshState() {
  const previous = state;
  stateRequest ??= fetch('/api/state', {cache: 'no-store'})
    .then(r => {
      if (!r.ok) throw new Error('Could not load the preview.');
      return r.json();
    })
    .then(next => {
      if (state === previous || next.revision > state.revision) applyState(next);
    })
    .finally(() => { stateRequest = null; });
  return stateRequest;
}

void refreshState().catch(() => {});

function connectWs() {
  const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
  const ws = new WebSocket(`${proto}//${location.host}/ws`);
  ws.onopen = () => statusDotEl.classList.remove('disconnected');
  ws.onmessage = (ev) => applyState(JSON.parse(ev.data));
  ws.onclose = () => {
    statusDotEl.classList.add('disconnected');
    setTimeout(connectWs, 1000);
  };
}
connectWs();
