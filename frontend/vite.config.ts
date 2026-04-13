import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

// Dev: proxy /api (including /api/ws) to the Rust backend on :3000 so the
// frontend always uses relative URLs. In production the backend serves the
// built frontend itself, so same-origin requests work without proxying.
export default defineConfig({
	plugins: [sveltekit()],
	server: {
		proxy: {
			'/api': {
				target: 'http://localhost:3000',
				changeOrigin: true,
				ws: true,
			},
		},
	},
});
