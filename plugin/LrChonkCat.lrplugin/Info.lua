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

    VERSION = { major = 0, minor = 1, revision = 0 },
}
