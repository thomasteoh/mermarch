-- Draws ```mermarch blocks while pandoc builds a document.
--
--   pandoc report.md --lua-filter rust/pandoc/mermarch.lua -o report.pdf
--
-- PDF gets vector PDF, HTML gets SVG, Word and PowerPoint get 288 dpi PNG and
-- Markdown gets Mermaid. Set `mermarch-format` in the metadata to override that.
-- For HTML, `interactive=true` on a block, or `mermarch-interactive: true` in the
-- metadata, embeds a viewer that can switch views. Other formats stay static.
-- Set MERMARCH to the program's path if it isn't on your PATH.

local program = os.getenv("MERMARCH") or "mermarch"
local format, always

-- The program prints what's wrong before it stops, so there's no need to
-- repeat the drawing's source, which is what pandoc's own message holds.
local function run(args, input)
  local ok, result = pcall(pandoc.pipe, program, args, input)
  if ok then return result end
  local code = type(result) == "table" and result.error_code
  if code == 1 or code == 2 then error("mermarch couldn't draw a diagram, see the message above", 0) end
  error("mermarch couldn't start `" .. program .. "`. Set MERMARCH to the program's path", 0)
end

local function pick()
  if FORMAT:match("latex") or FORMAT:match("beamer") or FORMAT:match("context") then return "pdf" end
  if FORMAT:match("html") or FORMAT:match("epub") or FORMAT:match("revealjs") then return "svg" end
  if FORMAT:match("gfm") or FORMAT:match("commonmark") or FORMAT:match("markdown") then return "mermaid" end
  return "png"
end

local mime = { pdf = "application/pdf", svg = "image/svg+xml", png = "image/png" }

-- References become text of the document, so their links work and citations go
-- through citeproc like any others.
local function sources(block, args)
  local list = { "refs", "-" }
  for i = 5, #args do list[#list + 1] = args[i] end
  local out = {}
  for i, r in ipairs(pandoc.json.decode(run(list, block.text), false)) do
    if i > 1 then out[#out + 1] = pandoc.Str(";"); out[#out + 1] = pandoc.Space() end
    out[#out + 1] = pandoc.Superscript({ pandoc.Str(r.mark) })
    out[#out + 1] = pandoc.Space()
    local words = r.text ~= "" and pandoc.read(r.text, "markdown").blocks[1].content or pandoc.Inlines({ pandoc.Str(r.url or "") })
    local busy = false
    words:walk({ Cite = function() busy = true end, Link = function() busy = true end })
    if r.url and not busy then
      out[#out + 1] = pandoc.Link(words, r.url)
    else
      for _, w in ipairs(words) do out[#out + 1] = w end
      if r.url then out[#out + 1] = pandoc.Space(); out[#out + 1] = pandoc.Link({ pandoc.Str("(link)") }, r.url) end
    end
  end
  if #out > 0 then out[#out + 1] = pandoc.Str(".") end
  return pandoc.Inlines(out)
end

local function draw(block)
  if not block.classes:includes("mermarch") then return nil end
  local source_dir = "."
  if PANDOC_STATE.input_files[1] and PANDOC_STATE.input_files[1] ~= "-" then
    source_dir = pandoc.path.directory(PANDOC_STATE.input_files[1])
  end
  if block.attributes.table then
    local name = block.identifier ~= "" and ("block #" .. block.identifier) or "mermarch block"
    local rows = run({ "table", block.attributes.table, "-", "--dir", block.attributes.dir or source_dir, "--name", name }, block.text)
    local blocks = pandoc.read(rows, "markdown").blocks
    if block.attributes.caption and blocks[1] and blocks[1].t == "Table" then
      blocks[1].caption.long = { pandoc.Plain(pandoc.read(block.attributes.caption, "markdown").blocks[1].content) }
      blocks[1].identifier = block.identifier
    end
    return blocks
  end
  local wants = block.attributes.interactive
  local live = format == "svg" and (wants == "true" or (always and wants ~= "false"))
  local args = { "render", "-", "--format", live and "html" or format, "--dir", block.attributes.dir or source_dir,
    "--name", block.identifier ~= "" and ("block #" .. block.identifier) or "mermarch block" }
  if block.attributes.view then
    table.insert(args, "--view")
    table.insert(args, block.attributes.view)
  end
  if not live then args[#args + 1] = "--no-refs" end
  local result = run(args, block.text)
  local caption = block.attributes.caption
  local cited = pandoc.Inlines({})
  if not live then args[#args] = nil; cited = sources(block, args) end
  if format == "mermaid" then
    local out = { pandoc.CodeBlock(result, pandoc.Attr("", { "mermaid" })) }
    if caption then out[2] = pandoc.Para({ pandoc.Emph(pandoc.read(caption, "markdown").blocks[1].content) }) end
    if #cited > 0 then out[#out + 1] = pandoc.Para(cited) end
    return out
  end
  if live then
    local function safe(s) return (s:gsub("&", "&amp;"):gsub('"', "&quot;"):gsub("<", "&lt;")) end
    local height = (block.attributes.height or "620"):match("^%d+") or "620"
    local frame = pandoc.RawBlock("html", '<iframe title="' .. safe(caption or "Interactive diagram") ..
      '" style="width:100%;height:' .. height .. 'px;border:1px solid #c5ced6;border-radius:8px" sandbox="allow-scripts allow-popups allow-popups-to-escape-sandbox" srcdoc="' .. safe(result) .. '"></iframe>')
    if not caption then return frame end
    return pandoc.Figure({ frame }, { pandoc.Plain(pandoc.read(caption, "markdown").blocks[1].content) }, pandoc.Attr(block.identifier))
  end
  local name = pandoc.sha1(result) .. "." .. format
  pandoc.mediabag.insert(name, mime[format], result)
  local attr = {}
  if block.attributes.width then attr.width = block.attributes.width end
  if block.attributes.height then
    attr.height = block.attributes.height
  elseif FORMAT:match("latex") or FORMAT:match("pdf") or FORMAT:match("beamer") then
    -- Leaves room for the caption. Pandoc keeps the picture's shape.
    attr.height = FORMAT:match("beamer") and "65%" or "85%"
  end
  local words = caption and pandoc.read(caption, "markdown").blocks[1].content or {}
  local image = pandoc.Image(words, name, "", pandoc.Attr("", {}, attr))
  if caption then
    local full = words:clone()
    if #cited > 0 then
      if not caption:match("[%.%?!]$") then full:insert(pandoc.Str(".")) end
      full:insert(pandoc.Space())
      full:extend(cited)
    end
    return pandoc.Figure({ pandoc.Plain({ image }) }, { pandoc.Plain(full) }, pandoc.Attr(block.identifier))
  end
  if #cited > 0 then return { pandoc.Para({ image }), pandoc.Para(cited) } end
  return pandoc.Para({ image })
end

return {
  { Meta = function(m)
    format = m["mermarch-format"] and pandoc.utils.stringify(m["mermarch-format"]) or pick()
    always = m["mermarch-interactive"] == true
  end },
  { CodeBlock = draw },
}
