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
        public void m_ShowProgress(IInstallerUi self, RustStr message, float ratio) => self.ShowProgress(message.ToString(), ratio);
        public void m_Fatal(IInstallerUi self, RustStr message) => self.Fatal(message.ToString());
        public void m_Error(IInstallerUi self, RustStr message) => self.Error(message.ToString());
        public void m_NothingToDo(IInstallerUi self) => self.NothingToDo();
        public bool m_Confirm(IInstallerUi self, RustStr message) => self.Confirm(message.ToString());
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
            : this(DefaultEnvironmentIo.m_New(crt_Std.mod_Path.s_Path.Of(S(environmentDir))), http, projectDir, ui)
        {
        }

        // whether the version range of a dependency is an exact version
        internal static bool IsExact(string range) => crt_Vpai.m_IsExact(S(range));

        private static RustStr S(string text) => ((crt_Alloc.mod_String.s_String)text).m_AsStr();

        private static T Ok<T>(crt_Core.mod_Result.s_Result<T, crt_Alloc.mod_String.s_String> result) => result.Value switch
        {
            crt_Core.mod_Result.s_Result<T, crt_Alloc.mod_String.s_String>.v_Ok ok => ok.f_0,
            crt_Core.mod_Result.s_Result<T, crt_Alloc.mod_String.s_String>.v_Err err => throw new Exception(err.f_0.ToString()),
            _ => throw new InvalidOperationException(),
        };

        // config.json of VPAI
        public static VpaiConfig ParseConfig(string json) => Ok(VpaiConfig.m_Parse(S(json)));

        // false if nothing is installed
        public async RustTask<bool> Install(VpaiConfig config, string? editorUnityVersion)
        {
            var editor = editorUnityVersion == null
                ? crt_Core.mod_Option.s_Option<RustStr>.v_None.instance
                : crt_Core.mod_Option.s_Option<RustStr>.v_Some.ctor(S(editorUnityVersion));
            return Ok(await crt_Vpai.m_Install<IHttpClient, IInstallerUi, HttpClientWitness, InstallerUiWitness>(
                config, editor, _envIo, _http, S(_projectDir), _ui));
        }
    }
}
