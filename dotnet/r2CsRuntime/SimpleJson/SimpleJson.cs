#nullable disable
/*
 * This was a part of https://github.com/anatawa12/VPMPackageAutoInstaller.
 * This is a part of https://github.com/anatawa12/SimpleJson, changed for r2CsRuntime: integers are
 * `long`, a duplicated key is kept as another entry (the first one is found), the errors are
 * JsonException, and the writer takes the line ending and the indent.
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
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;

// minimum json parser with JsonObj, List<object>, string, long, double, bool, and null
// This doesn't use Dictionary because it can't save order
namespace Anatawa12.SimpleJson
{
    public sealed class JsonException : Exception
    {
        public JsonException(string message) : base(message)
        {
        }
    }

    public sealed class JsonObj
    {
        public readonly List<(string, object)> Obj;

        public JsonObj() => Obj = new List<(string, object)>();

        // with the same values
        public JsonObj(JsonObj other) => Obj = new List<(string, object)>(other.Obj);

        public int Count => Obj.Count;

        public void Add(string key, object value) => Obj.Add((key, value));

        private int IndexOf(string key)
        {
            for (int i = 0; i < Obj.Count; i++)
                if (Obj[i].Item1 == key)
                    return i;
            return -1;
        }

        public bool TryGet(string key, out object value)
        {
            var i = IndexOf(key);
            value = i < 0 ? null : Obj[i].Item2;
            return i >= 0;
        }

        public object GetOrPut(string key, Func<object> getDefault)
        {
            if (!TryGet(key, out var value)) Add(key, value = getDefault());
            return value;
        }

        // returns whether the key had a value (`old`), which is replaced at its place
        public bool Put(string key, object value, out object old)
        {
            var i = IndexOf(key);
            old = i < 0 ? null : Obj[i].Item2;
            if (i < 0) Add(key, value);
            else Obj[i] = (key, value);
            return i >= 0;
        }

        // returns whether the key had a value (`old`)
        public bool Remove(string key, out object old)
        {
            var i = IndexOf(key);
            old = i < 0 ? null : Obj[i].Item2;
            if (i >= 0) Obj.RemoveAt(i);
            return i >= 0;
        }
    }

    public static class JsonValue
    {
        // a copy with copies of the objects and the arrays in it
        public static object Clone(object value)
        {
            if (value is JsonObj obj)
            {
                var copy = new JsonObj();
                foreach (var pair in obj.Obj) copy.Add(pair.Item1, Clone(pair.Item2));
                return copy;
            }

            if (value is List<object> list) return list.ConvertAll(Clone);
            return value;
        }

        // without regard to the order of the keys of the objects
        public static bool Same(object a, object b)
        {
            if (a is JsonObj objA && b is JsonObj objB)
                return objA.Count == objB.Count
                       && objA.Obj.All(p => objB.TryGet(p.Item1, out var item) && Same(p.Item2, item));
            if (a is List<object> listA && b is List<object> listB)
                return listA.Count == listB.Count && listA.Zip(listB, Same).All(same => same);
            return Equals(a, b);
        }
    }

    public sealed class JsonParser
    {
        enum TokenType : sbyte
        {
            None,

            // {}
            OpenBrace,
            CloseBrace,

            // []
            OpenBracket,
            CloseBracket,
            Comma,
            Colon,
            Literal,
        }

        private readonly string _input;
        private int _cursor;

        private JsonParser(string input)
        {
            _input = input;
            _cursor = 0;
        }

        // the value of the whole input
        public static object Parse(string input)
        {
            var parser = new JsonParser(input);
            var result = parser.ParseValue();
            parser.CheckEof();
            return result;
        }

        private object ParseValue()
        {
            var token = NextToken();
            switch (token.Item1)
            {
                case TokenType.Literal:
                    return token.Item2;
                case TokenType.OpenBracket:
                    List<object> list = new List<object>();
                    if ((token = NextToken()).Item1 != TokenType.CloseBracket)
                    {
                        _token = token;
                        list.Add(ParseValue());
                        while ((token = NextToken()).Item1 != TokenType.CloseBracket)
                        {
                            if (token.Item1 != TokenType.Comma)
                                throw new JsonException($"invalid json: unexpected token: {token.Item1}");
                            list.Add(ParseValue());
                        }
                    }

                    return list;

                case TokenType.OpenBrace:
                    JsonObj dict = new JsonObj();
                    if ((token = NextToken()).Item1 != TokenType.CloseBrace)
                    {
                        if (token.Item1 != TokenType.Literal || !(token.Item2 is string key0))
                            throw new JsonException($"invalid json: unexpected token: {token.Item1}");

                        if ((token = NextToken()).Item1 != TokenType.Colon)
                            throw new JsonException($"invalid json: unexpected token: {token.Item1}");

                        dict.Add(key0, ParseValue());

                        while ((token = NextToken()).Item1 != TokenType.CloseBrace)
                        {
                            if (token.Item1 != TokenType.Comma)
                                throw new JsonException($"invalid json: unexpected token: {token.Item1}");

                            if ((token = NextToken()).Item1 != TokenType.Literal || !(token.Item2 is string key))
                                throw new JsonException($"invalid json: unexpected token: {token.Item1}");

                            if ((token = NextToken()).Item1 != TokenType.Colon)
                                throw new JsonException($"invalid json: unexpected token: {token.Item1}");

                            dict.Add(key, ParseValue());
                        }
                    }

                    return dict;

                default:
                    throw new JsonException($"invalid json: unexpected token: {token.Item1}");
            }
        }

        private (TokenType, object) _token;

        private (TokenType, object) NextToken()
        {
            if (_token.Item1 != TokenType.None)
            {
                var result = _token;
                _token = default;
                return result;
            }

            return ComputeNextToken();
        }

        private (TokenType, object) ComputeNextToken()
        {
            char c;
            while ((c = GetMoveChar()) == '\u0020' || c == '\u000A' || c == '\u000D' || c == '\u0009')
            {
            }
            // now c is first non-whitespace char

            switch (c)
            {
                case '{': return (TokenType.OpenBrace, null);
                case '}': return (TokenType.CloseBrace, null);
                case '[': return (TokenType.OpenBracket, null);
                case ']': return (TokenType.CloseBracket, null);
                case ',': return (TokenType.Comma, null);
                case ':': return (TokenType.Colon, null);

                // keyword literals
                case 't':
                    if (GetMoveChar() != 'r' || GetMoveChar() != 'u' || GetMoveChar() != 'e')
                        throw new JsonException("invalid json: unknown token starting 't'");
                    return (TokenType.Literal, true);
                case 'f':
                    if (GetMoveChar() != 'a' || GetMoveChar() != 'l' || GetMoveChar() != 's' || GetMoveChar() != 'e')
                        throw new JsonException("invalid json: unknown token starting 'f'");
                    return (TokenType.Literal, false);
                case 'n':
                    if (GetMoveChar() != 'u' || GetMoveChar() != 'l' || GetMoveChar() != 'l')
                        throw new JsonException("invalid json: unknown token starting 'n'");
                    return (TokenType.Literal, null);

                // string literal
                case '"': return (TokenType.Literal, StringLiteral());

                // numeric literal
                case '-':
                case '+':
                case '0':
                case '1':
                case '2':
                case '3':
                case '4':
                case '5':
                case '6':
                case '7':
                case '8':
                case '9':
                    return (TokenType.Literal, NumericLiteral(c));
                case '\0':
                    throw new JsonException("invalid json: unexpected eof");
                default:
                    throw new JsonException(InvalidChar(c));
            }
        }

        private string StringLiteral()
        {
            StringBuilder builder = new StringBuilder();
            char c;
            while ((c = GetMoveChar()) != '"')
            {
                if (c == '\\')
                {
                    switch (c = GetMoveChar())
                    {
                        case '"':
                            builder.Append('"');
                            break;
                        case '\\':
                            builder.Append('\\');
                            break;
                        case '/':
                            builder.Append('/');
                            break;
                        case 'b':
                            builder.Append('\b');
                            break;
                        case 'f':
                            builder.Append('\f');
                            break;
                        case 'n':
                            builder.Append('\n');
                            break;
                        case 'r':
                            builder.Append('\r');
                            break;
                        case 't':
                            builder.Append('\t');
                            break;
                        case 'u':
                            c = (char)0;
                            c |= (char)(HexChar() << 12);
                            c |= (char)(HexChar() << 8);
                            c |= (char)(HexChar() << 4);
                            c |= (char)(HexChar() << 0);
                            builder.Append(c);
                            break;
                        default:
                            throw new JsonException(InvalidChar(c));
                    }
                }
                else if ('\u0020' <= c)
                {
                    builder.Append(c);
                }
                else
                {
                    throw new JsonException(InvalidChar(c));
                }
            }

            return builder.ToString();
        }

        private int HexChar()
        {
            var c = GetMoveChar();
            if ('0' <= c && c <= '9')
                return c - '0';
            if ('a' <= c && c <= 'f')
                return c - 'a' + 10;
            if ('A' <= c && c <= 'F')
                return c - 'A' + 10;
            throw new JsonException(InvalidChar(c));
        }

        private static string InvalidChar(char c)
        {
            return $"invalid json: invalid char: '{c}' ({(int)c:x2})";
        }

        private void CheckEof()
        {
            char c;
            while (char.IsWhiteSpace(c = GetMoveChar()))
            {
            }

            if (c != '\0')
                throw new JsonException(InvalidChar(c));
        }

        private object NumericLiteral(char c)
        {
            var start = _cursor - 1;
            if (c == '+' || c == '-')
                c = GetMoveChar();

            if (c == '0')
                c = GetMoveChar();
            else
                c = SkipIntegerLiteral(c);

            if (c == '.')
            {
                c = SkipIntegerLiteral(GetMoveChar());
            }

            if (c == 'e' || c == 'E')
            {
                if ((c = GetMoveChar()) == '+' || c == '-')
                    c = GetMoveChar();
                c = SkipIntegerLiteral(c);
            }

            _cursor--;
            var str = _input.Substring(start, _cursor - start);

            if (long.TryParse(str, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var l)) return l;
            if (double.TryParse(str, NumberStyles.Float, CultureInfo.InvariantCulture, out var d)) return d;
            throw new JsonException($"invalid json: invalid number: {str}");
        }

        private char SkipIntegerLiteral(char c)
        {
            while (true)
            {
                if ('0' <= c && c <= '9')
                {
                }
                else
                {
                    return c;
                }

                c = GetMoveChar();
            }
        }

        private char GetMoveChar()
        {
            var cur = _cursor++;
            return cur >= _input.Length ? '\0' : _input[cur];
        }
    }

    public sealed class JsonWriter
    {
        private readonly StringBuilder _builder = new StringBuilder();
        private readonly string _colon;
        private readonly string _indent;

        private JsonWriter(string colon, string indent)
        {
            _colon = colon;
            _indent = indent;
        }

        // the JSON on one line
        public static string Write(object obj) => new JsonWriter(":", "").Write(obj, "");

        // the JSON with a line for each item, indented by two spaces
        public static string WritePretty(object obj, string newLine) => new JsonWriter(": ", "  ").Write(obj, newLine);

        private string Write(object obj, string newLine)
        {
            WriteValue(obj, newLine);
            return _builder.ToString();
        }

        // `newLine` is the line ending with the indent of the value
        private void WriteValue(object o, string newLine)
        {
            if (o == null) _builder.Append("null");
            else if (o is string s) WriteString(s);
            else if (o is double d) _builder.Append(FormatNumber(d));
            else if (o is bool b) _builder.Append(b ? "true" : "false");
            else if (o is JsonObj obj) WriteItems('{', obj.Obj, '}', newLine);
            else if (o is List<object> list) WriteItems('[', list.Select(x => ((string)null, x)), ']', newLine);
            else _builder.Append(((long)o).ToString(CultureInfo.InvariantCulture));
        }

        // "R" may not round-trip on .NET Framework / old Mono, so fall back to "G17" there
        private static string FormatNumber(double d)
        {
            var str = d.ToString("R", CultureInfo.InvariantCulture);
            if (double.Parse(str, NumberStyles.Float, CultureInfo.InvariantCulture) != d)
                str = d.ToString("G17", CultureInfo.InvariantCulture);
            // read back as a float, not as an integer
            return str.IndexOf('.') < 0 && str.IndexOf('E') < 0 ? str + ".0" : str;
        }

        private void WriteString(string s)
        {
            _builder.Append('"');
            foreach (var c in s)
            {
                if (c == '"') _builder.Append("\\\"");
                else if (c == '\\') _builder.Append("\\\\");
                else if (c < '\u0020') _builder.Append("\\u").Append(((int)c).ToString("x4"));
                else _builder.Append(c);
            }

            _builder.Append('"');
        }

        // the entries of an object, or the items of an array (without keys)
        private void WriteItems(char open, IEnumerable<(string, object)> items, char close, string newLine)
        {
            _builder.Append(open);
            var any = false;
            foreach (var pair in items)
            {
                if (any) _builder.Append(',');
                any = true;
                _builder.Append(newLine).Append(_indent);
                if (pair.Item1 != null)
                {
                    WriteString(pair.Item1);
                    _builder.Append(_colon);
                }

                WriteValue(pair.Item2, newLine + _indent);
            }

            if (any) _builder.Append(newLine);
            _builder.Append(close);
        }
    }
}
