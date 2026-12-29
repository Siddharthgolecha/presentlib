export function sequentialSlideIndex(slides, index, direction) {
  const step = Math.sign(direction);
  if (!step) return null;
  for (let next = index + step; next >= 0 && next < slides.length; next += step) {
    if (!slides[next]?.hidden) return next;
  }
  return null;
}

export function firstVisibleSlideIndex(slides) {
  const index = slides.findIndex(slide => !slide.hidden);
  return index < 0 ? 0 : index;
}
