// Conventional Commits, as the CLAUDE.md of the repository requires.
export default {
  extends: ['@commitlint/config-conventional'],
  plugins: [
    {
      rules: {
        // The repository's rules forbid an agent as co-author.
        'no-co-authored-by': ({ raw }) => [
          !/^Co-Authored-By:/im.test(raw ?? ''),
          'commits carry no Co-Authored-By trailer (see CLAUDE.md)',
        ],
      },
    },
  ],
  rules: {
    'header-max-length': [2, 'always', 100],
    'body-max-line-length': [2, 'always', 100],
    'no-co-authored-by': [2, 'always'],
  },
};
