# Self-running decks

A self-running deck plays like a film: a lobby loop, a recorded walk-through, or a story told before a talk. Every slide advances on its own, and a click skips ahead.

The worked example is the Escape Velocity film in [cookbook Scenario 2](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-2-self-running-cinematic-film). [Film grammar](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/06-structure-and-presentation.md#film-grammar) explains the visual language. The animation documentation describes the timing helpers that turn captions into a timeline. Read them before writing a scene.

## The narration sets the clock

Write each scene's narration first, one caption per idea.

- Each caption stays up long enough to be read: about 200 words a minute, and never less than 3 s.
- Everything else is timed from the captions. A fact appears while its caption is on screen, and an object that the narration names appears as it is named.
- The scene ends when the last caption has been read and the last effect has finished, plus a short hold (300–600 ms) before the transition.
- Generate the timings from the captions with the documented helpers, so that editing a caption retimes the scene. Never type delays by hand.

## Scene grammar

- **Layers in reading order.** The hero visual first, then numbered annotations, then a data rail of three to five figures, each pinned to the caption that mentions it. Bring in no more than one new thing at a time.
- **Layers may overlap.** A film scene is the overlay case the skill's layout rule allows: a plate, a path and a moving object drawn on top of each other. Text, charts and diagrams that carry content are still laid out in containers.
- **Fixed furniture.** Keep the same caption bar, chapter label and progress marker on every scene. Make it one reusable part, so it is identical everywhere.
- **Continuity.** Morph within a chapter, so shared objects glide to their new places. Fade through black between chapters.
- **Photographs.** A slow push (about 104–112 %) over the whole scene keeps a still image alive. Crop so the subject survives the push.
- **Exits.** An object that leaves does so before the next caption, not on top of it.
- **Captions and sound.** The on-screen captions carry the story, so the film works with the sound off. Narration and music support the captions and don't replace them. For a video clip inside a scene, give it captions of its own. Check the documentation for the limits that sound puts on movie export.
- **Credits.** End with the sources and the photo, music and font credits.

## Timing rules

- A slide's timer must outlast its last effect and its last caption. The documentation describes what happens when it doesn't, and what lint checks. Lint cannot know reading time, so judge that yourself.
- An effect that repeats until the slide ends is meant to be cut off. An effect with a fixed number of repeats must finish first.
- Leave on-click effects out of a self-running deck.
- Keep resting states inside the slide, and mark anything that leaves the frame on purpose, such as an overscaled push-in.

## Checking a self-running deck

1. Lint and build strictly, as in section 7 of the skill.
2. Look at each scene's opening frame. Static previews cannot show the motion itself.
3. Watch every scene in Studio, reading each caption aloud. If you cannot finish it, give it more time.
4. Watch a few scenes in PowerPoint's slide show. To make a video, use PowerPoint's movie export, and watch the result for scenes that are cut short.

Long films do a lot of work at build time. Compute each scene's layout once, and see the documentation for the script time budget.
