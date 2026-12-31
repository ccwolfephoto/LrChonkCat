-- How the plugin talks to the analyzer program. No Lightroom calls, so it can be
-- tested outside Lightroom. See context/local/interfaces/plugin-analyzer.md.
local Analyzer = {}

Analyzer.FORMAT_VERSION = '2'

-- One argument for the macOS shell, whatever characters it holds.
function Analyzer.quote(argument)
    return "'" .. argument:gsub("'", "'\\''") .. "'"
end

function Analyzer.command(binary, catalog, runDir, mode)
    local quote = Analyzer.quote
    return table.concat({
        quote(binary), 'analyze',
        '--catalog', quote(catalog),
        '--out', quote(runDir),
        '--mode', mode == 'live' and 'live' or 'snapshot',
    }, ' ')
end

-- Returns the code and message in status.txt, or nil if there is no usable status.
-- A format version this plugin does not know gives the code 'version'.
function Analyzer.parseStatus(text)
    if not text then return nil end
    local version, code, message = text:match('^(%d+)\n([%w_]+)\n([^\n]*)')
    if not version then return nil end
    if version ~= Analyzer.FORMAT_VERSION then return 'version', '' end
    return code, message
end

-- Returns the percentage and phase in progress.txt, or nil.
function Analyzer.parseProgress(text)
    local percent, phase = (text or ''):match('^(%d+) ([^\n]*)')
    return tonumber(percent), phase
end

return Analyzer
