const { sdkInfo, compileAsync, compileRequest, buildDocument, exportProject, previewProject } = require("./presentlib_node.node");

class Container {
  constructor(children = []) {
    this.children = children;
  }

  add(element) {
    this.children.push(element);
    return element;
  }

  addTitle(id, text) {
    return this.add({kind: "h1", id, text});
  }

  addText(id, text, attrs = {}) {
    return this.add({kind: "p", id, text, attrs});
  }

  group(kind, id, attrs) {
    const group = this.add({kind, id, attrs, children: []});
    return new Container(group.children);
  }

  row(id, attrs = {}) { return this.group("row", id, attrs); }
  column(id, attrs = {}) { return this.group("column", id, attrs); }
  grid(id, attrs = {}) { return this.group("grid", id, attrs); }
}

class Slide extends Container {
  constructor(slide) {
    super(slide.children);
    this.spec = slide;
  }
}

class Presentation {
  constructor(title) {
    this.document = { version: 1, title, slides: [] };
  }

  addSlide(slide) {
    if (typeof slide === "string") {
      const authored = {id:slide, children:[]};
      this.document.slides.push(authored);
      return new Slide(authored);
    }
    this.document.slides.push(slide);
    return slide;
  }

  compile(options = {}) {
    return compile({ ...options, version: 1, input: {type:"document", document:this.document} });
  }

  pptxBytes() {
    return buildDocument(JSON.stringify(this.document));
  }
}

/** Serialize transport only. Rust owns validation and all diagnostics. */
async function compile(request) {
  return JSON.parse(await compileAsync(JSON.stringify(request)));
}

module.exports = { Container, Slide, capabilities: () => JSON.parse(sdkInfo()), compile, compileRequest, Presentation, buildDocument, exportProject, previewProject };
