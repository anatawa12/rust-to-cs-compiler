/*
 * This is a part of https://github.com/anatawa12/VPMPackageAutoInstaller.
 * 
 * MIT License
 * 
 * Copyright (c) 2022 anatawa12
 * 
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 * 
 * The above copyright notice and this permission notice shall be included in all
 * copies or substantial portions of the Software.
 * 
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
 * SOFTWARE.
 */

using System;
using System.IO;
using System.Text;
using UnityEditor;
using UnityEngine;
using r2CsRuntime;
using VrcGetVpm;
using DefaultEnvironmentIo = VrcGetVpm.crt_VrcGetVpm.mod_Io.mod_Tokio.s_DefaultEnvironmentIo;

namespace Anatawa12.VpmPackageAutoInstaller
{
    [InitializeOnLoad]
    public static class VpmPackageAutoInstaller
    {
        private const string ConfigGuid = "9028b92d14f444e2b8c389be130d573f";

        private const string UserAgent =
            "VpmPackageAutoInstaller/0.3 (github:anatawa12/VpmPackageAutoInstaller) " +
            "vrc-get-vpm (github:vrc-get/vrc-get, transpiled to C# by github:anatawa12/rust-to-cs-compiler)";

        private static readonly string[] ToBeRemoved =
        {
            ConfigGuid,
            // the dll file
            "93e23fe9bbc86463a9790ebfd1fef5eb",
            // the folder
            "4b344df74d4849e3b2c978b959abd31b",
        };

        static VpmPackageAutoInstaller()
        {
#if UNITY_5_3_OR_NEWER
            Debug.Log("Unity Compilation Env. Skipping. You should see actual run from compiled dll");
#else
            DoAutoInstall();
#endif
        }

        private static async void DoAutoInstall()
        {
            if (IsDevEnv())
            {
                Debug.Log("In dev env. skipping auto install & remove self");
                return;
            }

            await System.Threading.Tasks.Task.Delay(1);

            bool installSuccessfull = DoInstall();

            RemoveSelf();

            if (!installSuccessfull)
                AssetDatabase.Refresh();
        }

        internal static bool IsDevEnv() => HasDefine("VPM_PACKAGE_AUTO_INSTALLER_DEV_ENV");

        private static bool IsNoPrompt() => HasDefine("VPM_PACKAGE_AUTO_INSTALLER_NO_PROMPT");

        private static bool HasDefine(string define)
        {
            BuildTarget target = EditorUserBuildSettings.activeBuildTarget;
            BuildTargetGroup buildTargetGroup = BuildPipeline.GetBuildTargetGroup(target);
            return PlayerSettings.GetScriptingDefineSymbolsForGroup(buildTargetGroup).Contains(define);
        }

        private sealed class EditorUi : IInstallerUi
        {
            private readonly bool _noPrompt = IsNoPrompt();

            public void ShowProgress(string message, Progress progress)
            {
                var ratio = (float)progress / (float)Progress.Finish;
                EditorUtility.DisplayProgressBar("VPAI Installer", message, ratio);
            }

            public void Fatal(string message) => EditorUtility.DisplayDialog("ERROR", message, "OK");

            public void Error(string message)
            {
                if (!_noPrompt)
                    EditorUtility.DisplayDialog("ERROR!", message, "OK");
                Debug.LogError(message);
            }

            public void NothingToDo()
            {
                if (!_noPrompt)
                    EditorUtility.DisplayDialog("Nothing TO DO!", "All Packages are Installed!", "OK");
            }

            public bool Confirm(string message) =>
                _noPrompt || EditorUtility.DisplayDialog("Confirm", message, "Install", "Cancel");
        }

        public static bool DoInstall()
        {
            EditorUtility.DisplayProgressBar("VPAI Installer", "Starting Installer...", 0.0f);
            try
            {
                var ui = new EditorUi();
                ui.ShowProgress("Loading VPAI config...", Progress.LoadingConfigJson);
                var configJson = AssetDatabase.GUIDToAssetPath(ConfigGuid);
                if (string.IsNullOrEmpty(configJson))
                {
                    ui.Fatal("config.json not found. installing package failed.");
                    return false;
                }

                var config = new VpaiConfig(File.ReadAllText(configJson, Encoding.UTF8));

                using var client = NetHttpClient.CreateDefaultClient(UserAgent);
                var installer = new Installer(DefaultEnvironmentIo.m_NewDefault(), new NetHttpClient(client),
                    Directory.GetCurrentDirectory(), ui);
                // Unity's main thread runs the installer to the end (the editor waits for it)
                if (!SingleThreadContext.Run(() => installer.Install(config, Application.unityVersion)))
                    return false;

                ui.ShowProgress("Refreshing Unity Package Manager...", Progress.RefreshingUnityPackageManger);
                ResolveUnityPackageManger();

                ui.ShowProgress("Almost done!", Progress.Finish);
                return true;
            }
            catch (Exception e)
            {
                Debug.LogError(e);
                EditorUtility.DisplayDialog("ERROR", "Error installing packages", "ok");
                return false;
            }
            finally
            {
                EditorUtility.ClearProgressBar();
            }
        }

        internal static void ResolveUnityPackageManger()
        {
            var method = typeof(UnityEditor.PackageManager.Client).GetMethod(
                name: "Resolve",
                bindingAttr: System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic |
                             System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.DeclaredOnly,
                binder: null,
                types: Type.EmptyTypes,
                modifiers: null);
            if (method != null)
                method.Invoke(null, null);
        }

        public static void RemoveSelf()
        {
            foreach (var remove in ToBeRemoved)
            {
                RemoveFileAsset(remove);
            }

            BurstPatch.UpdateBurstAssemblyFolders();
        }

        private static void RemoveFileAsset(string guid)
        {
            var path = AssetDatabase.GUIDToAssetPath(guid);
            if (File.Exists(path))
            {
                SetDirty(path);
                try
                {
                    File.Delete(path);
                    File.Delete(path + ".meta");
                }
                catch (IOException e)
                {
                    Debug.LogError($"error removing installer: {e}");
                }
            }
            else if (Directory.Exists(path))
            {
                SetDirty(path);
                try
                {
                    Directory.Delete(path);
                    File.Delete(path + ".meta");
                }
                catch (IOException e)
                {
                    Debug.LogError($"error removing installer: {e}");
                }
            }
        }

        private static void SetDirty(string path)
        {
            var asset = AssetDatabase.LoadAssetAtPath<UnityEngine.Object>(path);
            if (asset != null) EditorUtility.SetDirty(asset);
        }
    }
}
