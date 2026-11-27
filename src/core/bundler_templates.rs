//! Bundler configuration templates — port of `src/shared/bundler-templates.ts`.

/// Project "flavour" used by the create wizard and the config editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectFlavor {
    Angular,
    Vue,
    Vue2,
    React,
    Svelte,
    Solid,
    Core,
}

impl ProjectFlavor {
    fn vite_helper(self) -> &'static str {
        match self {
            ProjectFlavor::Angular => "angularConfig",
            ProjectFlavor::Vue | ProjectFlavor::Vue2 => "vueConfig",
            ProjectFlavor::React => "reactConfig",
            ProjectFlavor::Svelte => "svelteConfig",
            ProjectFlavor::Solid => "solidConfig",
            ProjectFlavor::Core => "typescriptConfig",
        }
    }
}

/// `vite.config.ts` content for the given flavour.
pub fn vite_template(flavor: ProjectFlavor) -> String {
    let helper = flavor.vite_helper();
    format!(
        "import {{ defineConfig, mergeConfig, UserConfig }} from 'vite'\n\
         import {{ {} }} from '@nativescript/vite'\n\n\
         export default defineConfig(({{ mode }}): UserConfig => {{\n  \
         return mergeConfig({}({{ mode }}), {{}})\n\
         }})\n",
        helper, helper
    )
}

/// `webpack.config.js` content.
pub fn webpack_template(_flavor: ProjectFlavor) -> String {
    "const webpack = require(\"@nativescript/webpack\");\n\n\
     module.exports = (env) => {\n\t\
     webpack.init(env);\n\n\t\
     // Learn how to customize:\n\t\
     // https://docs.nativescript.org/webpack\n\n\t\
     return webpack.resolveConfig();\n\
     };\n"
        .to_string()
}
