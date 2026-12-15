// Conventional Commits, as the CLAUDE.md of the repository requires.
// A credit line such as "Generated with Claude Code" or "written by Copilot".
const AGENT_CREDIT =
  /\b(generated|written|created|made|authored)\s+(with|by|using)\b[^\n]*\b(claude|copilot|chatgpt|gpt|gemini|cursor|codex|devin|aider)\b/i;

export default {
  extends: ['@commitlint/config-conventional'],
  // No message escapes the rules: merge commits keep every commit of a PR on `main`, so a
  // `fixup!`, a git-style `Revert "…"` or a merge of `main` into the branch would land as is.
  defaultIgnores: false,
  plugins: [
    {
      rules: {
        // The repository's rules forbid an agent as co-author, and any mention of an agent.
        'no-co-authored-by': ({ raw }) => [
          !/^Co-Authored-By:/im.test(raw ?? ''),
          'commits carry no Co-Authored-By trailer (see CLAUDE.md)',
        ],
        'no-agent-mention': ({ raw }) => [
          !AGENT_CREDIT.test(raw ?? ''),
          'commits do not credit an agent (see CLAUDE.md)',
        ],
      },
    },
  ],
  rules: {
    'header-max-length': [2, 'always', 100],
    'body-max-line-length': [2, 'always', 100],
    'no-co-authored-by': [2, 'always'],
    'no-agent-mention': [2, 'always'],
  },
};
