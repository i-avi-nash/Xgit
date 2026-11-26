// Test-only bulk verifier. Avoid PowerShell provider dispatch for every file in stress fixtures.
using System;
using System.Globalization;
using System.IO;
using System.Text;

namespace Xgit.TestSupport
{
    public static class FixtureFileVerifier
    {
        public static void Verify(string repository, string[] paths, int files, int commits, int dirty, int seed)
        {
            foreach (string path in paths)
            {
                int index = int.Parse(Path.GetFileNameWithoutExtension(path), CultureInfo.InvariantCulture);
                int revision = index < dirty ? commits : (commits - 1) - ((commits - 1 - index) % files);
                if (revision < 1) revision = 0;
                string expected = FormattableString.Invariant($"fixture-v2 seed={seed} file={index} revision={revision} ").PadRight(255, '.') + "\n";
                byte[] bytes = File.ReadAllBytes(Path.Combine(repository, path));
                if (bytes.Length != 256 || !bytes.AsSpan().SequenceEqual(Encoding.ASCII.GetBytes(expected)))
                    throw new InvalidDataException($"Unexpected file size/content: {path}");
            }
        }
    }
}
