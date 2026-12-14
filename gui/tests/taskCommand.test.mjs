import assert from 'node:assert/strict';
import { test } from 'node:test';
import { cleanPath, dirname, formatArguments, parseArguments } from '../src/lib/taskCommand.ts';

test('quoted values can follow an option or form a separate argument', () => {
  assert.deepEqual(parseArguments('  --dir="C:\\Program Files"  --tag "" data\\  '),
    ['--dir=C:\\Program Files', '--tag', '', 'data\\']);
  assert.deepEqual(parseArguments('/c "Nightly Backup.cmd"'), ['/c', 'Nightly Backup.cmd']);
  assert.deepEqual(parseArguments('  '), []);
  assert.throws(() => parseArguments('--dir "C:\\Program Files'), /double quote/);
});

test('editing preserves script names, empty values, quotes and literal backslashes', () => {
  const args = ['-File', 'Daily Job.ps1', '', 'C:\\Folder Name\\', '\\\\server\\my files',
    'a\\"b', 'say "hello"', "O'Brien", 'a\tb', 'C:\\', '文 件'];
  assert.deepEqual(parseArguments(formatArguments(args)), args);
});

test('Explorer paths and working directories keep their original separators and roots', () => {
  assert.equal(cleanPath(' "C:\\Program Files\\tool.exe" '), 'C:\\Program Files\\tool.exe');
  assert.equal(dirname('"C:\\tool.exe"'), 'C:\\');
  assert.equal(dirname('D:/app.exe'), 'D:/');
  assert.equal(dirname('\\\\server\\share\\tool.exe'), '\\\\server\\share');
  assert.equal(dirname('/app'), '/');
  assert.equal(dirname('python'), '');
});
