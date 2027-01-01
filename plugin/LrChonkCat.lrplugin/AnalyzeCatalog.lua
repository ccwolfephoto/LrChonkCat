-- Runs the bundled analyzer on the open catalog and shows its report.
-- The catalog is only read; this script changes nothing in Lightroom.

local LrApplication = import 'LrApplication'
local LrBinding = import 'LrBinding'
local LrDialogs = import 'LrDialogs'
local LrFileUtils = import 'LrFileUtils'
local LrFunctionContext = import 'LrFunctionContext'
local LrPathUtils = import 'LrPathUtils'
local LrPrefs = import 'LrPrefs'
local LrProgressScope = import 'LrProgressScope'
local LrTasks = import 'LrTasks'
local LrView = import 'LrView'

local Analyzer = require 'Analyzer'
local version = require('Info').VERSION

local INSTALL_GUIDE = 'https://github.com/ccwolfephoto/LrChonkCat/blob/main/packaging/INSTALL.md'

local title = string.format('LrChonkCat %d.%d.%d', version.major, version.minor, version.revision)
if version.build then
    title = title .. ' (' .. version.build .. ')'
end

local function read(path)
    if LrFileUtils.exists(path) then
        return LrFileUtils.readFile(path)
    end
end

-- Returns the mode and which breakdowns to make, or nothing if cancelled.
local function chooseOptions(context, catalogPath)
    local prefs = LrPrefs.prefsForPlugin()
    local properties = LrBinding.makePropertyTable(context)
    properties.mode = prefs.mode or 'snapshot'
    -- Every breakdown is made until the user says otherwise.
    for _, breakdown in ipairs(Analyzer.BREAKDOWNS) do
        properties[breakdown.key] = prefs[breakdown.key] ~= false
    end

    local f = LrView.osFactory()
    local how = {
        title = 'How to analyze:',
        fill_horizontal = 1,
        f:radio_button {
            title = 'Analyze a temporary copy (recommended)',
            value = LrView.bind 'mode',
            checked_value = 'snapshot',
        },
        f:radio_button {
            title = 'Read the catalog file directly, without the most recent changes',
            value = LrView.bind 'mode',
            checked_value = 'live',
        },
    }
    local what = { title = 'What to analyze:', fill_horizontal = 1 }
    for _, breakdown in ipairs(Analyzer.BREAKDOWNS) do
        table.insert(what, f:checkbox { title = breakdown.title, value = LrView.bind(breakdown.key) })
    end
    local result = LrDialogs.presentModalDialog {
        title = title,
        actionVerb = 'Analyze',
        contents = f:column {
            bind_to_object = properties,
            spacing = f:control_spacing(),
            f:static_text { title = 'Catalog: ' .. catalogPath },
            f:group_box(how),
            f:group_box(what),
        },
    }
    if result == 'ok' then
        prefs.mode = properties.mode
        local choices = {}
        for _, breakdown in ipairs(Analyzer.BREAKDOWNS) do
            choices[breakdown.key] = properties[breakdown.key]
            prefs[breakdown.key] = properties[breakdown.key]
        end
        return properties.mode, choices
    end
end

local function newRunDir()
    local temp = LrPathUtils.getStandardFilePath('temp')
    local name = string.format('run-%d-%d', os.time(), math.random(100000, 999999))
    local runDir = LrPathUtils.child(LrPathUtils.child(temp, 'LrChonkCat'), name)
    LrFileUtils.createAllDirectories(runDir)
    return runDir
end

-- Runs the analyzer while showing its progress. Returns the run folder, the exit
-- status and whether the user cancelled.
local function analyze(context, binary, catalogPath, mode, choices)
    local runDir = newRunDir()
    local progress = LrProgressScope { title = 'Analyzing catalog size', functionContext = context }
    local finished, cancelled = false, false

    LrTasks.startAsyncTask(function()
        while not finished do
            if progress:isCanceled() and not cancelled then
                cancelled = true
                local file = io.open(LrPathUtils.child(runDir, 'cancel'), 'w')
                if file then file:close() end
            end
            local percent, phase = Analyzer.parseProgress(read(LrPathUtils.child(runDir, 'progress.txt')))
            if percent and not cancelled then
                progress:setPortionComplete(percent, 100)
                progress:setCaption(phase)
            end
            LrTasks.sleep(0.5)
        end
    end)

    local exit = LrTasks.execute(Analyzer.command(binary, catalogPath, runDir, mode, choices))
    finished = true
    progress:done()
    return runDir, exit, cancelled
end

local function run(context)
    LrDialogs.attachErrorDialogToFunctionContext(context)

    if WIN_ENV then
        LrDialogs.message(title, 'Windows is not supported yet.', 'info')
        return
    end
    local binary = _PLUGIN.path
    for _, part in ipairs({ 'bin', 'macos', 'chonkcat' }) do
        binary = LrPathUtils.child(binary, part)
    end
    if not LrFileUtils.exists(binary) then
        LrDialogs.message(title, 'This copy of the plugin does not include the analyzer program. '
            .. 'Install a zip from the Releases page, or run scripts/build-analyzer.sh.', 'critical')
        return
    end

    local catalogPath = LrApplication.activeCatalog():getPath()
    local mode, choices = chooseOptions(context, catalogPath)
    if not mode then return end

    local runDir, exit, cancelled = analyze(context, binary, catalogPath, mode, choices)
    local code, message = Analyzer.parseStatus(read(LrPathUtils.child(runDir, 'status.txt')))

    if code == 'ok' or code == 'ok_partial' or code == 'ok_unstable' then
        local report = LrPathUtils.child(runDir, 'report.html')
        if LrTasks.execute('/usr/bin/open ' .. Analyzer.quote(report)) ~= 0 then
            LrDialogs.message(title, 'The report could not be opened. It is at:\n' .. report, 'warning')
        end
    elseif code == 'cancelled' or (not code and cancelled) then
        return
    elseif code == 'version' then
        LrDialogs.message(title, 'The plugin and analyzer versions do not match. Reinstall the plugin.',
            'critical')
    elseif code then
        LrDialogs.message('The catalog could not be analyzed', message, 'critical')
    else
        LrDialogs.message('The analyzer did not run',
            'macOS may have blocked it. To allow it, see "If macOS blocks the analyzer" in INSTALL.md:\n'
            .. INSTALL_GUIDE .. '\n\nExit status: ' .. tostring(exit), 'critical')
    end
end

LrFunctionContext.postAsyncTaskWithContext('LrChonkCat.analyze', run)
