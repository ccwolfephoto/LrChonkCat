-- Runs the plugin's scripts outside Lightroom, with stand-ins for the SDK calls they use.
-- Usage: luajit tests/plugin/smoke.lua [plugin-folder/ expected-version]
local plugin = arg[1] or 'plugin/LrChonkCat.lrplugin/'
local expected = arg[2] or '0.0.0 (source)'
package.path = plugin .. '?.lua;' .. package.path

local function readFile(path)
    local file = io.open(path, 'rb')
    if not file then return nil end
    local text = file:read('*a')
    file:close()
    return text
end

local quote = require('Analyzer').quote
local temp = os.tmpname() .. ' dir'
assert(os.execute('mkdir -p ' .. quote(temp)) == 0)

-- What one run of the menu item does with the given settings.
local function menuItem(case)
    local seen = { messages = {}, commands = {} }
    local pollers = {}
    local function poll()
        for _, task in ipairs(pollers) do
            if coroutine.status(task) ~= 'dead' then assert(coroutine.resume(task)) end
        end
    end
    local view = setmetatable({}, { __index = function() return function() return {} end end })
    local mocks = {
        LrApplication = {
            activeCatalog = function()
                return { getPath = function() return case.catalog or '/tmp/Test Catalog.lrcat' end }
            end,
        },
        LrBinding = {
            makePropertyTable = function()
                seen.properties = {}
                return seen.properties
            end,
        },
        LrDialogs = {
            attachErrorDialogToFunctionContext = function() end,
            message = function(message, info)
                table.insert(seen.messages, { message = message, info = info })
            end,
            presentModalDialog = function(dialog)
                seen.title = dialog.title
                -- What the user changes in the dialog.
                for key, value in pairs(case.choose or {}) do seen.properties[key] = value end
                return case.answer or 'ok'
            end,
        },
        LrFileUtils = {
            exists = function(path)
                if path:find('/bin/macos/chonkcat', 1, true) and case.binary ~= nil then
                    return case.binary
                end
                return readFile(path) ~= nil
            end,
            readFile = readFile,
            createAllDirectories = function(path)
                seen.runDir = path
                assert(os.execute('mkdir -p ' .. quote(path)) == 0)
            end,
        },
        LrFunctionContext = { postAsyncTaskWithContext = function(_, run) run({}) end },
        LrPathUtils = {
            child = function(path, name) return path .. '/' .. name end,
            getStandardFilePath = function() return temp end,
        },
        LrPrefs = { prefsForPlugin = function() return case.prefs or {} end },
        LrProgressScope = function()
            return {
                isCanceled = function() return case.cancel == true end,
                setPortionComplete = function() end,
                setCaption = function() end,
                done = function() end,
            }
        end,
        LrTasks = {
            startAsyncTask = function(task)
                table.insert(pollers, coroutine.create(task))
                poll()
            end,
            sleep = function() coroutine.yield() end,
            execute = function(command)
                table.insert(seen.commands, command)
                if command:find('^/usr/bin/open ') then return 0 end
                if case.status then
                    local file = assert(io.open(seen.runDir .. '/status.txt', 'w'))
                    file:write(case.status)
                    file:close()
                end
                local exit = case.execute and case.execute(command) or 0
                poll()
                return exit
            end,
        },
        LrView = {
            osFactory = function() return view end,
            bind = function() return {} end,
        },
    }
    _G.import = function(name) return assert(mocks[name], 'unexpected import ' .. name) end
    _G._PLUGIN = { path = case.pluginPath or plugin:gsub('/$', '') }

    local info = dofile(plugin .. 'Info.lua')
    for _, item in ipairs(info.LrLibraryMenuItems) do
        dofile(plugin .. item.file)
    end
    return seen
end

local function opened(seen)
    return #seen.commands == 2 and seen.commands[2]:find('^/usr/bin/open .*report%.html') ~= nil
end

local seen = menuItem { binary = true, status = '2\nok\n\n' }
assert(seen.title == 'LrChonkCat ' .. expected, 'unexpected title: ' .. tostring(seen.title))
assert(seen.commands[1]:find("--catalog '/tmp/Test Catalog.lrcat'", 1, true), seen.commands[1])
assert(opened(seen) and #seen.messages == 0, 'the report should open')

assert(not seen.commands[1]:find('--skip', 1, true), 'every breakdown is made the first time')

-- What is unchecked is skipped, and stays unchecked next time.
local prefs = {}
seen = menuItem { binary = true, status = '2\nok\n\n', prefs = prefs,
    choose = { aiData = false, history = false } }
for _, prefsRun in ipairs { seen, menuItem { binary = true, status = '2\nok\n\n', prefs = prefs } } do
    local command = prefsRun.commands[1]
    assert(command:find('--skip-ai-data', 1, true) and command:find('--skip-history', 1, true), command)
    assert(not command:find('--skip-previews', 1, true), command)
end

prefs = {}
menuItem { binary = true, answer = 'cancel', prefs = prefs, choose = { previews = false } }
assert(prefs.previews == nil, 'a cancelled dialog should remember nothing')

seen = menuItem { binary = true, answer = 'cancel' }
assert(#seen.commands == 0, 'closing the dialog should run nothing')

seen = menuItem { binary = true, execute = function() return 137 end }
assert(seen.messages[1].info:find('macOS may have blocked it', 1, true), 'blocked message')

seen = menuItem { binary = true, status = '2\nno_space\nNot enough room.\n' }
assert(seen.messages[1].info == 'Not enough room.' and not opened(seen), 'analyzer message')

seen = menuItem { binary = true, status = '1\nok\n\n' }
assert(seen.messages[1].info:find('do not match', 1, true), 'version message')

seen = menuItem { binary = true, cancel = true }
assert(#seen.messages == 0 and readFile(seen.runDir .. '/cancel'), 'cancel should be passed on')

seen = menuItem { binary = false }
assert(seen.messages[1].info:find('does not include the analyzer', 1, true), 'missing program')

-- With a built analyzer, run it for real on paths with spaces, quotes and non-ASCII letters.
local built = 'analyzer/target/release/chonkcat'
if readFile(built) then
    local odd = temp .. "/Zoë's $HOME `x` catalog"
    local pluginPath = odd .. '/plug in.lrplugin'
    local catalog = odd .. '/catalog folder/Été.lrcat'
    assert(os.execute('mkdir -p ' .. quote(pluginPath .. '/bin/macos') .. ' '
        .. quote(odd .. '/catalog folder')) == 0)
    assert(os.execute('cp ' .. built .. ' ' .. quote(pluginPath .. '/bin/macos/chonkcat')) == 0)
    assert(os.execute('sqlite3 ' .. quote(catalog) .. ' "create table Adobe_images (id)"') == 0)

    seen = menuItem {
        catalog = catalog,
        pluginPath = pluginPath,
        execute = function(command) return os.execute(command .. ' >/dev/null') end,
    }
    assert(opened(seen), 'real run: ' .. tostring(seen.messages[1] and seen.messages[1].info))
    assert(readFile(seen.runDir .. '/report.html'), 'real run wrote no report')
    print('ran the built analyzer from the plugin')
end

os.execute('rm -rf ' .. quote(temp) .. ' ' .. quote((temp:gsub(' dir$', ''))))
print('smoke test passed')
