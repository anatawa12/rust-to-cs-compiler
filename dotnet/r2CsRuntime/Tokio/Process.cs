#nullable enable
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using r2CsRuntime;

namespace VrcGetVpm;

// tokio::process, the part vrc-get-vpm uses (unity_cli), on System.Diagnostics.Process.
public static partial class crt_Tokio
{
    public static partial class mod_Process
    {
        public sealed class s_Command
        {
            private readonly ProcessStartInfo _info;
            private readonly List<string> _args = new();

            private s_Command(string program)
            {
                _info = new ProcessStartInfo(program)
                {
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardInput = true,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true,
                };
            }

            private static string Str<P_S, W_S_AsRef>(P_S s)
                where W_S_AsRef : struct, crt_Core.mod_Convert.t_AsRef<P_S, crt_Std.mod_Ffi.mod_OsStr.s_OsStr> =>
                default(W_S_AsRef).m_AsRef(s).m_ToStringLossy().ToString();

            // `fn new<S: AsRef<OsStr>>(program: S) -> Command`
            public static s_Command m_New<P_S, W_S_AsRef_OsStr>(P_S l_program)
                where W_S_AsRef_OsStr : struct, crt_Core.mod_Convert.t_AsRef<P_S, crt_Std.mod_Ffi.mod_OsStr.s_OsStr> =>
                new(Str<P_S, W_S_AsRef_OsStr>(l_program));

            // `fn args<I: IntoIterator<Item = S>, S: AsRef<OsStr>>(&mut self, args: I) -> &mut Command`
            public s_Command m_Args<P_S, W_S_AsRef_OsStr>(IEnumerator<P_S> l_args)
                where W_S_AsRef_OsStr : struct, crt_Core.mod_Convert.t_AsRef<P_S, crt_Std.mod_Ffi.mod_OsStr.s_OsStr>
            {
                using (l_args as IDisposable)
                    while (l_args.MoveNext())
                        _args.Add(Str<P_S, W_S_AsRef_OsStr>(l_args.Current));
                return this;
            }

            // `fn env<K: AsRef<OsStr>, V: AsRef<OsStr>>(&mut self, key: K, val: V) -> &mut Command`
            public s_Command m_Env<P_K, P_V, W_K_AsRef_OsStr, W_V_AsRef_OsStr>(P_K l_key, P_V l_val)
                where W_K_AsRef_OsStr : struct, crt_Core.mod_Convert.t_AsRef<P_K, crt_Std.mod_Ffi.mod_OsStr.s_OsStr>
                where W_V_AsRef_OsStr : struct, crt_Core.mod_Convert.t_AsRef<P_V, crt_Std.mod_Ffi.mod_OsStr.s_OsStr>
            {
                _info.Environment[Str<P_K, W_K_AsRef_OsStr>(l_key)] = Str<P_V, W_V_AsRef_OsStr>(l_val);
                return this;
            }

            // `async fn output(&mut self) -> io::Result<Output>`: stdin is null, stdout and stderr are captured
            public RustTask<crt_Core.mod_Result.s_Result<crt_Std.mod_Process.s_Output, crt_Core.mod_Io.mod_Error.s_Error>> m_Output() =>
                IoTasks.Catch(() => IoTasks.Await(async token =>
                {
                    _info.Arguments = string.Join(" ", _args.ConvertAll(QuoteArgument));
                    using var process = StartProcess();
                    process.StandardInput.Close();
                    var stdout = new System.IO.MemoryStream();
                    var stderr = new System.IO.MemoryStream();
                    var copyOut = process.StandardOutput.BaseStream.CopyToAsync(stdout, 81920, token);
                    var copyErr = process.StandardError.BaseStream.CopyToAsync(stderr, 81920, token);
                    await System.Threading.Tasks.Task.WhenAll(copyOut, copyErr);
                    // the outputs are closed: the process has ended or is ending
                    await System.Threading.Tasks.Task.Run(() => process.WaitForExit(), token);
                    return new crt_Std.mod_Process.s_Output
                    {
                        f_status = new crt_Std.mod_Process.s_ExitStatus
                        {
                            f_code = crt_Core.mod_Option.s_Option<int>.v_Some.ctor(process.ExitCode),
                        },
                        f_stdout = new crt_Alloc.mod_Vec.s_Vec<byte>(stdout.ToArray()),
                        f_stderr = new crt_Alloc.mod_Vec.s_Vec<byte>(stderr.ToArray()),
                    };
                }));

            // the quoting of CommandLineToArgvW (what .NET's ArgumentList does), which
            // System.Diagnostics.Process parses Arguments with on every platform
            private static string QuoteArgument(string arg)
            {
                if (arg.Length != 0 && arg.IndexOfAny(new[] { ' ', '\t', '\n', '\v', '"' }) < 0)
                    return arg;
                var builder = new System.Text.StringBuilder("\"");
                var backslashes = 0;
                foreach (var c in arg)
                {
                    if (c == '\\')
                    {
                        backslashes++;
                        continue;
                    }
                    // backslashes before a quote are escaped, with the quote
                    builder.Append('\\', c == '"' ? backslashes * 2 + 1 : backslashes);
                    backslashes = 0;
                    builder.Append(c);
                }
                // and those before the closing quote
                builder.Append('\\', backslashes * 2);
                return builder.Append('"').ToString();
            }

            private Process StartProcess()
            {
                try
                {
                    return Process.Start(_info) ?? throw new System.IO.IOException($"failed to start {_info.FileName}");
                }
                catch (Win32Exception e)
                {
                    // the program is not found or not executable
                    throw new System.IO.FileNotFoundException(e.Message, _info.FileName, e);
                }
            }
        }
    }
}
