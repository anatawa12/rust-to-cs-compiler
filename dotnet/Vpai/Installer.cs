using System;
using System.Runtime.CompilerServices;
using r2CsRuntime;
using VrcGetVpm;
using DefaultEnvironmentIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo;
using VpaiConfig = VrcGetVpm.crt_Vpai.s_VpaiConfig;

[assembly: InternalsVisibleTo("Vpai.Tests")]

namespace Anatawa12.VpmPackageAutoInstaller
{
    // The dialogs and the progress bar of the installer; Unity's EditorUtility in the editor.
    internal interface IInstallerUi
    {
        // ratio: from 0 to 1
        void ShowProgress(string message, float ratio);

        // an error shown even without prompts (VPM_PACKAGE_AUTO_INSTALLER_NO_PROMPT)
        void Fatal(string message);

        // an error shown only with prompts; always logged
        void Error(string message);

        void NothingToDo();

        // true to install. Not asked without prompts.
        bool Confirm(string message);
    }

    // the witness of `InstallerUi` (vrc-get-ws/vpai) for IInstallerUi
    internal struct InstallerUiWitness : crt_Vpai.t_InstallerUi<IInstallerUi>
    {
        public void m_ShowProgress(IInstallerUi self, string message, float ratio) => self.ShowProgress(message, ratio);
        public void m_Fatal(IInstallerUi self, string message) => self.Fatal(message);
        public void m_Error(IInstallerUi self, string message) => self.Error(message);
        public void m_NothingToDo(IInstallerUi self) => self.NothingToDo();
        public bool m_Confirm(IInstallerUi self, string message) => self.Confirm(message);
    }

    // The install flow of VPAI (vrc-get-ws/vpai, transpiled), without Unity APIs.
    internal sealed class Installer
    {
        private readonly DefaultEnvironmentIo _envIo;
        private readonly IHttpClient _http;
        private readonly string _projectDir;
        private readonly IInstallerUi _ui;

        public Installer(DefaultEnvironmentIo envIo, IHttpClient http, string projectDir, IInstallerUi ui)
        {
            _envIo = envIo;
            _http = http;
            _projectDir = projectDir;
            _ui = ui;
        }

        // the environment (the settings, the package cache) in a folder; for the tests, which use only the
        // API of this namespace, as PostProcess renames the transpiled code in Release
        internal Installer(string environmentDir, IHttpClient http, string projectDir, IInstallerUi ui)
            : this(DefaultEnvironmentIo.m_New(crt_Std.mod_Path.s_Path.Of(environmentDir)), http, projectDir, ui)
        {
        }

        // whether the version range of a dependency is an exact version
        internal static bool IsExact(string range) => crt_Vpai.m_IsExact(range);


        // The errors (a `String` in Rust) are thrown, with the text as the message.

        // config.json of VPAI
        public static VpaiConfig ParseConfig(string json) => VpaiConfig.m_Parse(json);

        // false if nothing is installed
        public async RustTask<bool> Install(VpaiConfig config, string? editorUnityVersion)
        {
            var editor = editorUnityVersion == null
                ? crt_Core.mod_Option.s_Option<string>.v_None.instance
                : crt_Core.mod_Option.s_Option<string>.v_Some.ctor(editorUnityVersion);
            return await crt_Vpai.m_Install<IHttpClient, IInstallerUi, HttpClientWitness, InstallerUiWitness>(
                config, editor, _envIo, _http, _projectDir, _ui);
        }
    }
}
