import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { resolveCommit } from './src/lib/build-version';

const version = JSON.parse(readFileSync('./package.json', 'utf8')).version as string;
const commit = resolveCommit({
  env: process.env.WAKFOCUS_COMMIT,
  git: () =>
    execFileSync('git', ['rev-parse', '--short=7', 'HEAD'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }),
  stamp: readFileSync('./build-commit.txt', 'utf8'),
});

export default defineConfig(() => {
  return {
    plugins: [svelte()],
    base: './',
    define: {
      __WAKFOCUS_VERSION__: JSON.stringify(version),
      __WAKFOCUS_COMMIT__: JSON.stringify(commit),
    },
    resolve: {
      alias: {
        $lib: path.resolve('./src/lib'),
      },
    },
    build: {
      outDir: 'dist',
      emptyOutDir: true,
    },
  };
});
