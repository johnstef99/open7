import inertia from '@inertiajs/vite';
import { sentryVitePlugin } from '@sentry/bundler-plugins/vite';
import tailwindcss from '@tailwindcss/vite';
import { wgslVitePlugin } from '@vgpu/wgsl/loader-vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync } from 'node:fs';
import { defineConfig, lazyPlugins, type Plugin } from 'vite-plus';

const ENGINE = 'resources/js/lib/engine.wasm';

/** Compiles the Rust rules engine in src/game for the browser, where offline games run it. */
function buildEngine() {
    let output: string;
    try {
        output = execFileSync(
            'cargo',
            [
                'build',
                '--package=open7-wasm',
                '--target=wasm32-unknown-unknown',
                '--profile=wasm',
                '--message-format=json-render-diagnostics',
            ],
            { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] },
        );
    } catch (error) {
        // The Docker asset stage has no Rust: it copies in an engine built by an earlier stage.
        if ((error as NodeJS.ErrnoException).code === 'ENOENT' && existsSync(ENGINE)) return;
        throw error;
    }

    const wasm = output
        .split('\n')
        .filter((line) => line.startsWith('{'))
        .flatMap((line) => (JSON.parse(line) as { filenames?: string[] }).filenames ?? [])
        .find((file) => file.endsWith('.wasm'));
    if (!wasm) throw new Error('Cargo built no .wasm file for the engine');
    copyFileSync(wasm, ENGINE);
}

function engine(): Plugin {
    return {
        name: 'open7-engine',
        buildStart: buildEngine,
        configureServer(server) {
            server.watcher.add(['src/game', 'wasm/src']);
            server.watcher.on('change', (file) => {
                if (!/[/\\](src[/\\]game|wasm[/\\]src)[/\\].+\.rs$/.test(file)) return;
                // A compile error mid-edit shouldn't stop the dev server; the next save tries again.
                try {
                    buildEngine();
                } catch (error) {
                    server.config.logger.error(String(error instanceof Error ? error.message : error));
                }
            });
        },
    };
}

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**'],
    },
    plugins: lazyPlugins(() => [
        engine(),
        laravel({
            input: 'resources/js/app.tsx',
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        inertia(),
        react(),
        tailwindcss(),
        wgslVitePlugin(),
        // Uploads hidden source maps only when SENTRY_AUTH_TOKEN, SENTRY_ORG and SENTRY_PROJECT are set.
        sentryVitePlugin(),
    ]),
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
