#!/usr/bin/env python3
"""
Universal, publication-grade PDF generator for Markdown notes.
Usage:
  python3 generate_pdf.py <input.md> [output.pdf]

Guarantees across ALL chapters and standalone Markdown files:
  1. Universal Callout Protection: No note or callout is ever sliced across pages.
  2. Universal Heading Guard: No heading (H1-H5) is ever left orphaned at a page bottom.
  3. Universal Intro Binding: Any paragraph introducing code/diagrams (ending in ':') stays with its block.
  4. Automatic Chapter Breaks: Every new Chapter (H1) automatically starts on a fresh page.
  5. Scalable Table of Contents: Every Unit is formatted in an atomic card when an Index section is present.
"""

import argparse
import glob
import html
import os
import re
import socket
import subprocess
import sys
import time
import urllib.parse
import urllib.request
import gi

gi.require_version('WebKit2', '4.1')
gi.require_version('Gtk', '3.0')
from gi.repository import WebKit2, Gtk, GLib


def resolve_crossnote_dir():
    matches = sorted(
        glob.glob('/home/dev/.vscode/extensions/shd101wyy.markdown-preview-enhanced-*/crossnote'),
        reverse=True,
    )
    if not matches:
        raise RuntimeError('markdown-preview-enhanced crossnote directory not found')
    return matches[0]


CROSSNOTE_DIR = resolve_crossnote_dir()
VOID_TAGS = {'hr', 'br', 'img', 'meta', 'link'}


def read_file_safe(path):
    if os.path.exists(path):
        with open(path, 'r', encoding='utf-8') as f:
            return f.read()
    return ''


def find_free_port(preferred=3625):
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        if s.connect_ex(('127.0.0.1', preferred)) != 0:
            return preferred
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def slice_top_level_blocks(html_str):
    """Accurately slices HTML into top-level DOM block tokens."""
    tag_re = re.compile(r'<\/?([a-zA-Z0-9]+)(\s+[^>]*)?>')
    depth = 0
    blocks = []
    block_start = 0
    cur_tag = ''
    pos = 0
    while pos < len(html_str):
        m = tag_re.search(html_str, pos)
        if not m:
            break
        tag_text = m.group(0)
        tag_name = m.group(1).lower()
        is_closing = tag_text.startswith('</')
        is_self_closing = tag_text.endswith('/>') or tag_name in VOID_TAGS
        if depth == 0:
            block_start = m.start()
            cur_tag = tag_name
            if is_self_closing:
                blocks.append((cur_tag, html_str[block_start:m.end()]))
                pos = m.end()
                continue
            else:
                depth = 1
        else:
            if is_closing:
                if tag_name == cur_tag and depth == 1:
                    depth = 0
                    blocks.append((cur_tag, html_str[block_start:m.end()]))
                else:
                    depth -= 1
            elif not is_self_closing:
                depth += 1
        pos = m.end()
    return blocks


def compile_markdown(md_file, note_dir):
    """Render Markdown to HTML via VS Code's crossnote preview server."""
    port = find_free_port()
    proc = subprocess.Popen([
        '/usr/share/code/code',
        f'{CROSSNOTE_DIR}/../out/native/crossnote-serve.js',
        'serve', note_dir,
        '--port', str(port),
        '--build-dir', CROSSNOTE_DIR,
        '--vscode'
    ], env={'ELECTRON_RUN_AS_NODE': '1', 'PATH': '/usr/bin:/bin'}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    try:
        url = f'http://127.0.0.1:{port}/preview?file={urllib.parse.quote(md_file)}'
        last_err = None
        for _ in range(20):
            try:
                with urllib.request.urlopen(url, timeout=5) as resp:
                    page_html = resp.read().decode('utf-8')
                    start = page_html.find('data-html="') + len('data-html="')
                    m = re.search(r'"\s*>\s*</body>', page_html[start:])
                    end = start + m.start() if m else len(page_html)
                    return html.unescape(page_html[start:end])
            except Exception as exc:
                last_err = exc
                time.sleep(0.25)
        raise RuntimeError(f"Failed to fetch rendered HTML from crossnote server: {last_err}")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()


def restructure_blocks(raw_body):
    """Apply universal publication rules to top-level HTML blocks."""
    blocks = slice_top_level_blocks(raw_body)

    index_html = []
    body_html = []

    in_index = True
    i = 0
    while i < len(blocks):
        tag, content = blocks[i]

        # First H1 that is not 'Index' marks the beginning of chapters
        if tag == 'h1' and not re.search(r'id=["\']index["\']', content, flags=re.IGNORECASE):
            in_index = False

        if in_index:
            # Wrap each curriculum Unit / Section into an unbreakable card
            if tag == 'h3' and i + 1 < len(blocks) and blocks[i + 1][0] == 'ul':
                u_head = content
                u_body = blocks[i + 1][1]
                index_html.append(f'<div class="index-unit-card">{u_head}{u_body}</div>')
                i += 2
                if i < len(blocks) and blocks[i][0] == 'hr':
                    i += 1
                continue
            elif tag == 'hr':
                i += 1
                continue
            else:
                index_html.append(content)
                i += 1
        else:
            # Rule 1: Universal Intro Binding
            clean_text = re.sub(r'<[^>]+>', '', content).strip()
            if tag == 'p' and clean_text.endswith(':') and i + 1 < len(blocks) and blocks[i + 1][0] in ['pre', 'table', 'blockquote']:
                body_html.append(f'<div class="atomic-block">{content}{blocks[i + 1][1]}</div>')
                i += 2
                continue

            # Rule 2: Universal Code Block + Note/Quote Binding
            if tag == 'pre' and i + 1 < len(blocks) and blocks[i + 1][0] == 'blockquote':
                body_html.append(f'<div class="atomic-block">{content}{blocks[i + 1][1]}</div>')
                i += 2
                continue

            # Rule 3: Universal Heading Guard
            if tag in ['h2', 'h3', 'h4', 'h5'] and i + 1 < len(blocks):
                next_tag, next_content = blocks[i + 1]
                if next_tag in ['h3', 'h4', 'h5'] and i + 2 < len(blocks):
                    next2_tag, next2_content = blocks[i + 2]
                    body_html.append(f'<div class="heading-group">{content}{next_content}{next2_content}</div>')
                    i += 3
                    continue
                elif next_tag in ['p', 'ul', 'ol', 'table', 'div']:
                    body_html.append(f'<div class="heading-group">{content}{next_content}</div>')
                    i += 2
                    continue

            body_html.append(content)
            i += 1

    idx_str = ''.join(index_html)
    body_str = ''.join(body_html)

    if idx_str.strip():
        return f'<div class="index-section">{idx_str}</div><div class="page-break-chapter"></div><div class="main-content">{body_str}</div>'
    return f'<div class="main-content">{body_str}</div>'


def build_html(full_body):
    katex_css = read_file_safe(f'{CROSSNOTE_DIR}/dependencies/katex/katex.min.css')
    callout_css = read_file_safe(f'{CROSSNOTE_DIR}/styles/markdown-it-callout.css')
    preview_theme_css = read_file_safe(f'{CROSSNOTE_DIR}/styles/preview_theme/github-light.css')
    prism_css = read_file_safe(f'{CROSSNOTE_DIR}/styles/prism_theme/github.css')

    custom_css = """
    @page {
        size: A4;
        margin: 18mm 16mm 18mm 16mm;
    }

    .page-break-chapter {
        page-break-before: always !important;
        break-before: page !important;
        height: 0;
        margin: 0;
        padding: 0;
    }

    body {
        font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', 'Ubuntu', Helvetica, Arial, sans-serif !important;
        font-size: 13px !important;
        line-height: 1.55 !important;
        color: #1f2328 !important;
        background-color: #ffffff !important;
        padding: 0 !important;
        margin: 0 !important;
    }

    /* ================= ATOMIC CONTAINERS (Universal) ================= */
    .atomic-block,
    .heading-group,
    .callout,
    .index-unit-card,
    pre,
    blockquote,
    table,
    tr {
        display: block !important;
        position: relative !important;
        overflow: visible !important;
        break-inside: avoid !important;
        page-break-inside: avoid !important;
        -webkit-column-break-inside: avoid !important;
    }

    table {
        display: table !important;
    }
    tr {
        display: table-row !important;
    }

    /* ================= HEADINGS (Universal) ================= */
    h1, h2, h3, h4, h5, h6 {
        break-after: avoid !important;
        page-break-after: avoid !important;
        break-inside: avoid !important;
        page-break-inside: avoid !important;
        color: #0969da !important;
    }

    /* Every Chapter after the first automatically starts on a brand-new page */
    .main-content h1 {
        font-size: 21px !important;
        border-bottom: 2px solid #d0d7de !important;
        padding-bottom: 5px !important;
        margin-top: 0 !important;
        margin-bottom: 14px !important;
    }
    .main-content h1:not(:first-child) {
        page-break-before: always !important;
        break-before: page !important;
    }
    .main-content h2 {
        font-size: 16.5px !important;
        border-bottom: 1px solid #d0d7de !important;
        padding-bottom: 4px !important;
        margin-top: 22px !important;
        margin-bottom: 10px !important;
    }
    .main-content h3 {
        font-size: 14px !important;
        color: #1f2328 !important;
        margin-top: 16px !important;
        margin-bottom: 6px !important;
    }
    .main-content h4 {
        font-size: 13px !important;
        color: #24292f !important;
        margin-top: 12px !important;
        margin-bottom: 4px !important;
    }
    .main-content h5 {
        font-size: 12px !important;
        color: #57606a !important;
        margin-top: 10px !important;
        margin-bottom: 4px !important;
    }

    /* ================= INDEX STYLING (Universal across all units) ================= */
    .index-section {
        font-size: 9.8px !important;
        line-height: 1.28 !important;
    }
    .index-section h1 {
        font-size: 21px !important;
        font-weight: 700 !important;
        color: #0969da !important;
        border-bottom: 2px solid #d0d7de !important;
        padding-bottom: 3px !important;
        margin-bottom: 6px !important;
    }
    .index-section blockquote {
        background: #f6f8fa !important;
        border-left: 4px solid #0969da !important;
        padding: 5px 10px !important;
        border-radius: 4px !important;
        margin-bottom: 8px !important;
        font-size: 9.5px !important;
    }
    .index-unit-card {
        background: #f8fafc !important;
        border: 1px solid #e2e8f0 !important;
        border-radius: 6px !important;
        padding: 7px 12px !important;
        margin-bottom: 8px !important;
    }
    .index-unit-card h3 {
        font-size: 11.5px !important;
        font-weight: 700 !important;
        color: #0969da !important;
        margin-top: 0 !important;
        margin-bottom: 3px !important;
        border-bottom: 1px solid #cbd5e1 !important;
        padding-bottom: 2px !important;
    }
    .index-unit-card ul {
        margin: 1px 0 !important;
        padding-left: 16px !important;
    }
    .index-unit-card li {
        margin-bottom: 1px !important;
    }

    /* ================= CALLOUT NOTES (Universal) ================= */
    .callout {
        border-left: 4px solid #0969da !important;
        background-color: #f6f8fa !important;
        border-radius: 6px !important;
        margin: 12px 0 !important;
        padding: 10px 14px !important;
    }
    .callout-title {
        break-after: avoid !important;
        page-break-after: avoid !important;
        font-size: 12.5px !important;
        font-weight: 700 !important;
        color: #0969da !important;
        margin-bottom: 5px !important;
    }
    .callout ul {
        margin: 2px 0 !important;
        padding-left: 18px !important;
    }
    .callout li {
        margin-bottom: 3px !important;
    }

    /* ================= CODE BLOCKS (Universal) ================= */
    pre, pre code {
        font-family: 'JetBrains Mono', 'Fira Code', 'DejaVu Sans Mono', Consolas, monospace !important;
        font-size: 10px !important;
    }
    pre {
        background-color: #f6f8fa !important;
        border: 1px solid #d0d7de !important;
        border-radius: 6px !important;
        padding: 10px 12px !important;
        line-height: 1.34 !important;
        margin: 11px 0 !important;
    }

    /* ================= TABLES (Universal) ================= */
    table {
        width: 100% !important;
        border-collapse: collapse !important;
        margin: 12px 0 !important;
        font-size: 11px !important;
    }
    thead {
        display: table-header-group !important;
    }
    th, td {
        border: 1px solid #d0d7de !important;
        padding: 6px 9px !important;
    }
    th {
        background-color: #f6f8fa !important;
        font-weight: 600 !important;
    }

    /* ================= LISTS & TEXT ================= */
    li {
        break-inside: avoid !important;
        page-break-inside: avoid !important;
        margin-bottom: 3px !important;
    }
    p, li {
        orphans: 3 !important;
        widows: 3 !important;
    }
    hr {
        border: 0;
        height: 1px;
        background: #e2e8f0;
        margin: 16px 0;
    }
    """

    return f"""<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<style>
{katex_css}
{preview_theme_css}
{prism_css}
{callout_css}
{custom_css}
</style>
</head>
<body class="markdown-body">
{full_body}
</body>
</html>"""


def render_pdf(full_html, note_dir, pdf_file):
    loop = GLib.MainLoop()
    view = WebKit2.WebView()
    result = {'ok': False, 'error': None}

    def do_print():
        op = WebKit2.PrintOperation.new(view)
        s = Gtk.PrintSettings()
        s.set(Gtk.PRINT_SETTINGS_OUTPUT_URI, 'file://' + os.path.abspath(pdf_file))
        s.set(Gtk.PRINT_SETTINGS_PRINTER, 'Print to File')

        page_setup = Gtk.PageSetup()
        paper_size = Gtk.PaperSize.new(Gtk.PAPER_NAME_A4)
        page_setup.set_paper_size(paper_size)
        op.set_page_setup(page_setup)
        op.set_print_settings(s)

        def on_finished(_op):
            result['ok'] = True
            print(f"SUCCESS: Rendered professional PDF to {pdf_file}")
            loop.quit()

        def on_failed(_op, err):
            result['error'] = str(err)
            print(f"Print failed: {err}", file=sys.stderr)
            loop.quit()

        op.connect('finished', on_finished)
        op.connect('failed', on_failed)
        op.print_()

    view.connect('load-changed', lambda v, e: GLib.timeout_add(300, do_print) if e == WebKit2.LoadEvent.FINISHED else None)
    view.load_html(full_html, 'file://' + os.path.abspath(note_dir) + '/')

    def on_timeout():
        result['error'] = 'Render timed out after 30s'
        print("Timeout", file=sys.stderr)
        loop.quit()
        return False

    GLib.timeout_add_seconds(30, on_timeout)
    loop.run()
    if not result['ok']:
        sys.exit(1)


def main():
    parser = argparse.ArgumentParser(description='Generate a publication-grade PDF from any Markdown file.')
    parser.add_argument('input_md', help='Path to the input .md file')
    parser.add_argument('output_pdf', nargs='?', help='Optional output .pdf path (defaults to <input>.pdf)')
    args = parser.parse_args()

    md_file = os.path.abspath(args.input_md)
    if not os.path.isfile(md_file):
        print(f"Error: Markdown file not found: {md_file}", file=sys.stderr)
        sys.exit(1)

    pdf_file = os.path.abspath(args.output_pdf) if args.output_pdf else md_file.rsplit('.', 1)[0] + '.pdf'
    note_dir = os.path.dirname(md_file)

    print("1. Compiling Markdown via VS Code crossnote engine...")
    raw_body = compile_markdown(md_file, note_dir)

    print("2. Restructuring layout with universal publication rules...")
    full_body = restructure_blocks(raw_body)

    print("3. Inlining stylesheets and PDF page constraints...")
    full_html = build_html(full_body)

    print("4. Rendering publication-ready vector PDF...")
    render_pdf(full_html, note_dir, pdf_file)


if __name__ == '__main__':
    main()
