"""Zero-dependency HTML carousel renderer and local slide preview server."""

from __future__ import annotations

import html as _html
import threading
import uuid
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from os import PathLike
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from ._result import CompiledResult


def render_carousel_html(result: CompiledResult) -> str:
    """Render a self-contained, zero-CDN interactive slide carousel for notebooks."""
    svgs = result.svgs or ()
    if not svgs:
        return (
            f"<div><strong>presentlib</strong>: {result.slide_count} slide(s) "
            "compiled (no SVG preview requested).</div>"
        )

    cid = f"pl-carousel-{uuid.uuid4().hex[:10]}"
    slides_html = "".join(
        f'<div class="pl-slide" data-idx="{idx}" '
        f'style="display:{"block" if idx == 0 else "none"};line-height:0;">{svg}</div>'
        for idx, svg in enumerate(svgs)
    )
    badges: list[str] = []
    if result.errors:
        badges.append(
            f'<span style="background:#c62828;color:#fff;padding:2px 8px;'
            f'border-radius:10px;font-size:12px;">{len(result.errors)} error(s)</span>'
        )
    if result.warnings:
        badges.append(
            f'<span style="background:#ef6c00;color:#fff;padding:2px 8px;'
            f'border-radius:10px;font-size:12px;">{len(result.warnings)} warning(s)</span>'
        )
    if not badges:
        badges.append(
            '<span style="background:#17665b;color:#fff;padding:2px 8px;'
            'border-radius:10px;font-size:12px;">OK</span>'
        )

    diag_html = ""
    if result.diagnostics:
        items = "".join(
            f"<li><strong>{_html.escape(d.severity)}</strong> "
            f"({_html.escape(d.code)}): {_html.escape(d.message)}</li>"
            for d in result.diagnostics
        )
        diag_html = (
            '<details style="margin-top:8px;font-size:12px;color:#333;">'
            f"<summary>Diagnostics ({len(result.diagnostics)})</summary>"
            f'<ul style="margin:6px 0 0 18px;padding:0;">{items}</ul></details>'
        )

    btn_style = (
        "padding:4px 12px;border:1px solid #cbd5d9;background:#fff;"
        "border-radius:6px;cursor:pointer;font-size:13px;"
    )
    script = (
        f"(function(){{"
        f"var root=document.getElementById('{cid}');if(!root)return;"
        f"var slides=root.querySelectorAll('.pl-slide'),"
        f"counter=root.querySelector('.pl-counter'),idx=0;"
        f"function show(n){{idx=(n+slides.length)%slides.length;"
        f"for(var i=0;i<slides.length;i++)slides[i].style.display=i===idx?'block':'none';"
        f"counter.textContent=(idx+1)+' / '+slides.length;}}"
        f"root.querySelector('.pl-prev').onclick=function(){{show(idx-1);}};"
        f"root.querySelector('.pl-next').onclick=function(){{show(idx+1);}};"
        f"root.addEventListener('keydown',function(e){{"
        f"if(e.key==='ArrowLeft')show(idx-1);"
        f"if(e.key==='ArrowRight')show(idx+1);}});"
        f"}})();"
    )
    return (
        f'<div id="{cid}" tabindex="0" style="outline:none;max-width:960px;'
        f'font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;">'
        f'<div style="display:flex;align-items:center;gap:8px;margin-bottom:8px;">'
        f'<button type="button" class="pl-prev" style="{btn_style}">Prev</button>'
        f'<span class="pl-counter" style="font-size:13px;font-weight:600;min-width:48px;'
        f'text-align:center;">1 / {len(svgs)}</span>'
        f'<button type="button" class="pl-next" style="{btn_style}">Next</button>'
        f'<div style="margin-left:auto;display:flex;gap:6px;">{"".join(badges)}</div>'
        f"</div>"
        f'<div style="border:1px solid #d4dde0;border-radius:8px;overflow:hidden;'
        f'background:#fff;box-shadow:0 1px 4px rgba(0,0,0,.06);">{slides_html}</div>'
        f"{diag_html}"
        f"<script>{script}</script></div>"
    )


def _standalone_html(result: CompiledResult, title: str = "presentlib preview") -> str:
    return (
        "<!doctype html>"
        '<html lang="en"><head><meta charset="utf-8">'
        f"<title>{_html.escape(title)}</title>"
        '<meta name="viewport" content="width=device-width,initial-scale=1">'
        "<style>"
        "body{margin:0;padding:24px;background:#eef1f3;"
        "font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;}"
        "</style></head><body>"
        f"{render_carousel_html(result)}"
        "</body></html>"
    )


def preview_result(
    result: CompiledResult,
    *,
    open_browser: bool = True,
    port: int = 0,
    output_html: str | PathLike[str] | None = None,
    title: str = "presentlib preview",
) -> Path | None:
    """Write a standalone HTML slide preview or serve it on ``127.0.0.1``."""
    html = _standalone_html(result, title=title)
    if output_html is not None:
        path = Path(output_html)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(html, encoding="utf-8")
        return path

    payload = html.encode("utf-8")

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)

        def log_message(self, format: str, *args: object) -> None:
            return

    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    host, actual_port = server.server_address[:2]
    host_str = host.decode("ascii") if isinstance(host, bytes) else host
    url = f"http://{host_str}:{actual_port}/"
    print(f"Serving presentlib preview at {url} (Ctrl+C to stop)")
    if open_browser:
        threading.Thread(target=webbrowser.open, args=(url,), daemon=True).start()
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return None
