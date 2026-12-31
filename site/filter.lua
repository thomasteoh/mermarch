-- Shows each mermarch block of the docs as source with its drawing, runs the
-- commands the docs show, and turns links between Markdown files into links
-- between pages. Nothing here is typed in by hand, so the docs can't drift.
--
--   ```mermarch                       source beside or above the drawing
--   ```{.mermarch .wide}              the drawing gets the full width
--   ```{.mermarch .interactive}       the drawing is the interactive page
--   ```{.mermarch .drawing}           no source
--   ```{.mermarch .source}            no drawing, but it has to compile
--   ```{.mermarch .theme}             a theme file, which has to load
--   ```{.mermarch .part}              a fragment: source only, and only its syntax is checked
--   ```{.mermarch .fails}             has to fail or warn, and shows what the tool says. If it
--                                     only warns, the drawing follows. The sentence before it
--                                     says what's coming, such as "this is an error:"
--   ```{.mermarch file="a.mermarch"}  also saves it, for later blocks and commands on the page
--   ```{.json file="mermarch.json"}   any other language can be saved too
--   ```{.run}                         mermarch commands, one a line, with what they print
--   ```{.run status=1}                the last of them has to end with this exit code
--   ```{.run .result}                 what it prints is Markdown, and shows as such
--   ```{.help}                        the options every command takes
--
-- A drawing also takes `caption="..."`, `view=NAME`, `env=NAME`, `theme=NAME`
-- and `today=DATE`, and other options of `render` go in `as="--standalone"`. Files from `examples` can be included by name.

local program = assert(os.getenv("MERMARCH"), "set MERMARCH")
local work = assert(os.getenv("WORK"), "set WORK")
local out = assert(os.getenv("FIGURES"), "set FIGURES")
local page = assert(os.getenv("PAGE"), "set PAGE")
local count = 0

local function write(path, data)
  local f = assert(io.open(path, "wb"))
  f:write(data)
  f:close()
end

local function save(name, data)
  write(out .. "/" .. name, data)
  return "../figures/" .. name
end

local function escape(s)
  return (s:gsub("&", "&amp;"):gsub("<", "&lt;"):gsub('"', "&quot;"))
end

-- Runs a line in the page's folder. Gives what it printed, both kinds
-- together as a terminal shows them, and its exit code.
local function shell(line, input)
  write(work .. "/.in", input or "")
  local p = assert(io.popen(("cd '%s' && PATH=\"$PWD/.bin:$PATH\" && { %s\n} <.in 2>&1"):format(work, line)))
  local said = p:read("a")
  local _, _, code = p:close()
  return said, code or 0
end

local function stop(why, text, said)
  error(("%s: %s\n\n%s\n\n%s"):format(page, why, text, said or ""), 0)
end

local function quote(s) return "'" .. s:gsub("'", "'\\''") .. "'" end

local function options(block)
  local r = ""
  for _, k in ipairs({ "view", "env", "theme", "today" }) do
    if block.attributes[k] then r = r .. " --" .. k .. " " .. quote(block.attributes[k]) end
  end
  if block.attributes.as then r = r .. " " .. block.attributes.as end
  return r
end

-- What the tool prints to standard error would spoil a drawing, so it goes to a file.
local function draw(block, format)
  local said, code = shell(("mermarch render - --dir . --name %s --format %s%s 2>.said"):format(quote(block.attributes.file or page .. ".mermarch"), format, options(block)), block.text .. "\n")
  if code ~= 0 then
    local f = io.open(work .. "/.said")
    local why = f and f:read("a") or ""
    if why:find("nothing to draw", 1, true) and block.classes:includes("fails") then return "" end
    stop("this example doesn't work", block.text, why)
  end
  return said
end

local function about(block)
  return escape(block.attributes.caption or block.text:match('title "([^"]*)"') or "The drawing this source makes")
end

local function picture(block, svg)
  local w, h = svg:match('viewBox="[%d.-]+ [%d.-]+ ([%d.]+) ([%d.]+)"')
  local at = save(("%s-%02d.svg"):format(page, count), svg)
  -- Lazy pictures need their size, or the page jumps as they load.
  return ('<a class="shot" href="%s"><img src="%s" alt="%s" width="%d" height="%d" loading="lazy"></a>'):format(at, at, about(block), math.ceil(w), math.ceil(h))
end

local function base64url(s)
  local a = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
  return (s:gsub("..?.?", function(c)
    local b1, b2, b3 = c:byte(1, 3)
    local n = b1 * 65536 + (b2 or 0) * 256 + (b3 or 0)
    local r = ""
    for i = 0, #c do
      local k = (n >> (18 - 6 * i)) & 63
      r = r .. a:sub(k + 1, k + 1)
    end
    return r
  end))
end

local function named(source, file)
  if not file then return source end
  return pandoc.Div({ pandoc.RawBlock("html", '<p class="file">' .. escape(file) .. "</p>"), source }, pandoc.Attr("", { "named" }))
end

local function commands(block, is)
  local shown, last = {}, 0
  local result
  for line in block.text:gmatch("[^\n]+") do
    if not line:match("^mermarch ") and not line:match("^cat ") then stop("a run block takes mermarch commands", line) end
    local said, code = shell(line)
    said = said:gsub("%s+$", "")
    result, last = said, code
    shown[#shown + 1] = '<span class="ask">$ ' .. escape(line) .. "</span>" .. (is("result") and "" or "\n" .. (said == "" and '<span class="quiet">(prints nothing, and ends with ' .. code .. ")</span>" or escape(said)))
  end
  local want = tonumber(block.attributes.status or "0")
  if last ~= want then stop(("this ended with %d, not %d"):format(last, want), block.text, result) end
  local blocks = pandoc.Blocks({ pandoc.RawBlock("html", '<pre class="run">' .. table.concat(shown, "\n") .. "</pre>") })
  if is("result") then
    local inner = pandoc.read(result, "markdown").blocks:walk({ Table = Table })
    blocks:insert(pandoc.Div(inner, pandoc.Attr("", { "result-of" })))
  end
  return blocks
end

function CodeBlock(block)
  local is = function(c) return block.classes:includes(c) end
  local file = block.attributes.file
  if file then
    if file:find("..", 1, true) or file:sub(1, 1) == "/" then stop("a file has to stay in the page's folder", file) end
    shell("mkdir -p \"$(dirname " .. quote(file) .. ")\"")
    write(work .. "/" .. file, block.text .. "\n")
  end
  if is("run") then return commands(block, is) end
  if is("help") then
    local help = pandoc.pipe(program, { "help" }, "")
    return pandoc.CodeBlock(help:match("Options:%s*\n\n(.*)$"), pandoc.Attr("", { "text" }))
  end
  if not is("mermarch") then
    return file and named(pandoc.CodeBlock(block.text, pandoc.Attr("", { block.classes[1] or "text" })), file) or nil
  end
  local source = named(pandoc.CodeBlock(block.text, pandoc.Attr("", { "mermarch" })), file)
  if is("theme") then
    write(work .. "/.theme.mermarch", block.text .. "\n")
    local said, code = shell("mermarch render - --format svg --theme .theme.mermarch 2>&1 >/dev/null", "a = dataset\n")
    if code ~= 0 then stop("this theme doesn't load", block.text, said) end
    return source
  end
  if is("part") then
    local said, code = shell("mermarch fmt -", block.text .. "\n")
    if code ~= 0 then stop("this fragment has a mistake", block.text, said) end
    return source
  end
  if is("fails") then
    local said = shell(("mermarch check - --dir . --name %s%s"):format(quote(file or "example.mermarch"), options(block)), block.text .. "\n")
    if not said:find("%[[EW]%d+%]") then stop("this was meant to fail", block.text, said) end
    local failed = said:find("%[E%d+%]")
    local blocks = pandoc.Blocks({ source, pandoc.RawBlock("html", ('<pre class="run %s">%s</pre>'):format(failed and "bad" or "warned", escape((said:gsub("%s+$", ""))))) })
    if not failed then
      -- A view with nothing in it isn't worth showing, nor is a file of definitions.
      count = count + 1
      local svg = draw(block, "svg")
      if svg:find("data-id", 1, true) then blocks:insert(pandoc.RawBlock("html", "<figure>" .. picture(block, svg) .. "</figure>")) end
    end
    return blocks
  end
  count = count + 1
  if is("source") then
    draw(block, "svg")
    return source
  end
  local figure
  local broad = is("wide") or is("interactive") or is("drawing")
  if is("interactive") then
    local at = save(("%s-%02d.html"):format(page, count), draw(block, "html"))
    figure = ('<iframe class="page" src="%s" title="%s" loading="lazy"></iframe><p class="try"><a href="%s">Open it on its own</a></p>'):format(at, about(block), at)
  else
    local svg = draw(block, "svg")
    local w, h = svg:match('viewBox="[%d.-]+ [%d.-]+ ([%d.]+) ([%d.]+)"')
    -- Beside its source a drawing gets half the width.
    broad = broad or w / h > 1.4
    for line in block.text:gmatch("[^\n]+") do
      if #line > 50 then broad = true end
    end
    figure = picture(block, svg)
  end
  if block.attributes.caption then figure = figure .. "<figcaption>" .. escape(block.attributes.caption) .. "</figcaption>" end
  local blocks = pandoc.Blocks({})
  if not is("drawing") then
    blocks:insert(source)
    -- The playground has no folder to include from, and draws the file's own view.
    if not block.text:find("include", 1, true) and options(block) == "" and not is("interactive") then
      figure = figure .. ('<p class="try"><a href="../play/index.html#%s">Edit this in the playground</a></p>'):format(base64url(block.text .. "\n"))
    end
  end
  blocks:insert(pandoc.RawBlock("html", "<figure>" .. figure .. "</figure>"))
  local classes = { "example" }
  if broad then classes[2] = "wide" end
  return pandoc.Div(blocks, pandoc.Attr("", classes))
end

-- A reader who meets a red or amber box should already know it's meant, so the
-- sentence before each one has to say. Under a heading with a code, the
-- example has to give that code.
function Blocks(list)
  local codes = {}
  for i, b in ipairs(list) do
    if b.t == "Header" then
      codes = {}
      for c in pandoc.utils.stringify(b):gmatch("%f[%w][EW]%d%d%d%f[%W]") do codes[#codes + 1] = c end
    end
    local kind, said = (b.t == "RawBlock" and b.text or ""):match('^<pre class="run (%l+)">(.*)</pre>$')
    if kind then
      local lead = list[i - 2] and (list[i - 2].t == "Para" or list[i - 2].t == "Plain") and pandoc.utils.stringify(list[i - 2]) or ""
      local last = lead:gsub(".*[.?!] ", "")
      local clear = kind == "bad" and (last:find("%f[%a]errors?%f[%A]") or last:find("%f[%a]fails?%f[%A]")) or kind == "warned" and (last:find("warn") or last:find("%f[%a]note%f[%A]"))
      if not clear or last:sub(-1) ~= ":" then
        stop(("the sentence before this example has to end with a colon and say it's %s"):format(kind == "bad" and "an error, or that it fails" or "a warning"), lead, said)
      end
      for c in last:gmatch("%f[%w][EW]%d%d%d%f[%W]") do codes[#codes + 1] = c end
      for _, c in ipairs(codes) do
        if not said:find("[" .. c .. "]", 1, true) then stop("this example doesn't give " .. c, lead, said) end
      end
    end
  end
end

function Link(link)
  local file, rest = link.target:match("^([%w-]+)%.md(.*)$")
  if file then
    link.target = file:lower() .. ".html" .. rest
    return link
  end
end

-- A wide table scrolls inside its own box on a phone.
function Table(t)
  return pandoc.Div({ t }, pandoc.Attr("", { "table" }))
end
