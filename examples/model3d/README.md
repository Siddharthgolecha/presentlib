# Editable PowerPoint 3D model

This example uses a binary glTF cube built from eight vertices and twelve triangles. The PNG is a hand-drawn static poster for previews and for PowerPoint versions without model support.

From the repository root, build and verify the example.

```sh
presentlib build examples/model3d/deck.html -o /tmp/presentlib-model3d.pptx --svg /tmp/presentlib-model3d-svg
presentlib inspect examples/model3d/deck.html --native
presentlib verify examples/model3d/deck.html --native --fail-on-loss
```

Open the generated deck in a desktop PowerPoint version that supports 3D models and select the cube to rotate it.
