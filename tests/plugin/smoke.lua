-- Runs the plugin's scripts outside Lightroom, with stand-ins for the SDK calls they use.
-- Usage: luajit tests/plugin/smoke.lua [plugin-folder/ expected-version]
local plugin = arg[1] or 'plugin/LrChonkCat.lrplugin/'
local expected = arg[2] or '0.0.0 (source)'
package.path = plugin .. '?.lua;' .. package.path

local shown = {}
local mocks = {
    LrApplication = {
        activeCatalog = function()
            return { getPath = function() return '/tmp/Test Catalog.lrcat' end }
        end,
    },
    LrDialogs = {
        message = function(message, info) shown.message, shown.info = message, info end,
    },
}
_G.import = function(name) return assert(mocks[name], 'unexpected import ' .. name) end

local info = dofile(plugin .. 'Info.lua')
for _, item in ipairs(info.LrLibraryMenuItems) do
    dofile(plugin .. item.file)
end

assert(shown.message == 'LrChonkCat ' .. expected, 'unexpected title: ' .. tostring(shown.message))
assert(shown.info:find('/tmp/Test Catalog.lrcat', 1, true), 'catalog path missing from dialog')
print('smoke test passed')
