import test from "node:test";
import assert from "node:assert/strict";

import { SlidePlayer } from "./player.mjs";
import { firstVisibleSlideIndex, sequentialSlideIndex } from "./navigation.mjs";

const slides = [
  {hidden:false},
  {hidden:true},
  {hidden:true},
  {hidden:false},
  {hidden:true},
];

test("sequential navigation skips hidden slides in both directions", () => {
  assert.equal(sequentialSlideIndex(slides, 0, 1), 3);
  assert.equal(sequentialSlideIndex(slides, 3, -1), 0);
  assert.equal(sequentialSlideIndex(slides, 1, 1), 3);
  assert.equal(sequentialSlideIndex(slides, 1, -1), 0);
});

test("physical slide indexes remain directly addressable", () => {
  assert.equal(slides[1].hidden, true);
  assert.equal(sequentialSlideIndex(slides, 0, 0), null);
});

test("sequential boundaries and all-hidden decks have no destination", () => {
  assert.equal(sequentialSlideIndex(slides, 3, 1), null);
  assert.equal(sequentialSlideIndex(slides, 0, -1), null);
  assert.equal(sequentialSlideIndex([{hidden:true},{hidden:true}], 0, 1), null);
  assert.equal(firstVisibleSlideIndex([{hidden:true},{hidden:false}]), 1);
  assert.equal(firstVisibleSlideIndex([{hidden:true}]), 0);
});

test("presenter forward and backward callbacks use the visible sequence", () => {
  const moves = [];
  const player = Object.create(SlidePlayer.prototype);
  player.count = slides.length;
  player.index = 0;
  player.target = 0;
  player.objects = null;
  player.callbacks = {
    settings: () => undefined,
    sequential: (index, direction) => sequentialSlideIndex(slides, index, direction),
    advance: index => moves.push(index),
    backward: index => moves.push(index),
  };

  player.forward();
  assert.deepEqual(moves, [3]);
  player.index = 3;
  player.target = 3;
  player.backward();
  assert.deepEqual(moves, [3, 0]);
});
