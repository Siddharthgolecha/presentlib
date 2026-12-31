const { buildDocument, exportProject, previewProject } = require("./presentlib_node.node");

class Presentation {
  constructor(title) {
    this.document = { version: 1, title, slides: [] };
  }

  addSlide(slide) {
    this.document.slides.push(slide);
    return slide;
  }

  pptxBytes() {
    return buildDocument(JSON.stringify(this.document));
  }
}

module.exports = { Presentation, buildDocument, exportProject, previewProject };
