return {
    LrSdkVersion = 14.3,
    LrSdkMinimumVersion = 6.0,

    LrToolkitIdentifier = 'com.ccwolfephoto.lrchonkcat',
    LrPluginName = 'LrChonkCat',

    -- Appears under Library > Plug-in Extras.
    LrLibraryMenuItems = {
        {
            title = 'Analyze Catalog Size',
            file = 'AnalyzeCatalog.lua',
        },
    },

    -- Replaced by scripts/package.py; release versions come from the Git tag.
    VERSION = { major = 0, minor = 0, revision = 0, build = 'source' },
}
