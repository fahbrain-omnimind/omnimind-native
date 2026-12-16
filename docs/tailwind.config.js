module.exports = {
  darkMode: 'class',
  content: ['./docs/index.html'],
  theme: {
    extend: {
      fontFamily: {
        sans: ['Inter', 'system-ui', '-apple-system', 'sans-serif'],
        mono: ['JetBrains Mono', 'ui-monospace', 'SFMono-Regular', 'monospace'],
      },
      colors: {
        obsidian: {
          950: '#050810',
          900: '#090E1A',
          850: '#0E1525',
          800: '#131D31',
          700: '#1D2B45',
        },
        telemetry: {
          cyan: '#22D3EE',
          emerald: '#34D399',
          amber: '#F59E0B',
          rose: '#FB7185',
          violet: '#A78BFA',
        },
      },
    },
  },
  plugins: [],
};
