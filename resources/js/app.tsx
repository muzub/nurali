import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import { initializeTheme } from './lib/theme';

initializeTheme();

void createInertiaApp({
    serverHead: true,
    progress: {
        color: 'var(--primary)',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
