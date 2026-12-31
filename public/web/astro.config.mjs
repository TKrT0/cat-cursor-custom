import { defineConfig } from 'astro/config';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  site: 'https://tkrt0.github.io',
  base: '/cat-cursor-custom',
  output: 'static',
  vite: {
    plugins: [tailwindcss()],
  },
});
