-- Phase 0 launch check: shows that Lightroom Classic loads and runs the plugin.
-- Reads the catalog path only; runs no external program and changes nothing.

local LrApplication = import 'LrApplication'
local LrDialogs = import 'LrDialogs'

local version = require('Info').VERSION

local catalog = LrApplication.activeCatalog()

LrDialogs.message(
    string.format('LrChonkCat %d.%d.%d', version.major, version.minor, version.revision),
    'The plugin launched.\n\nCatalog:\n' .. catalog:getPath(),
    'info'
)
