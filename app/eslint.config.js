// @ts-check
import comments from "@eslint-community/eslint-plugin-eslint-comments/configs";
import js from "@eslint/js";
import { defineConfig, globalIgnores } from "eslint/config";
import tseslint from "typescript-eslint";

const dangerousHtml =
  "dangerouslySetInnerHTML is banned: render text, never raw HTML.";

export default defineConfig([
  globalIgnores(["dist/", "src/generated/", "src-tauri/", "node_modules/"]),
  js.configs.recommended,
  tseslint.configs.strictTypeChecked,
  tseslint.configs.stylisticTypeChecked,
  comments.recommended,
  {
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    linterOptions: {
      reportUnusedDisableDirectives: "error",
      reportUnusedInlineConfigs: "error",
    },
    rules: {
      // P1.0 C1: a disable comment names its rules and says why. Inline
      // config comments such as `/* eslint some-rule: off */` are banned, so
      // disable comments are the only escape.
      "@eslint-community/eslint-comments/no-unlimited-disable": "error",
      "@eslint-community/eslint-comments/require-description": "error",
      "@eslint-community/eslint-comments/no-use": [
        "error",
        {
          allow: [
            "eslint-disable",
            "eslint-enable",
            "eslint-disable-line",
            "eslint-disable-next-line",
          ],
        },
      ],
      // P1.0 M4, A9, C1: no raw HTML anywhere in the frontend, in JSX or in
      // createElement props. no-restricted-syntax holds only this ban, and
      // no comment may disable it.
      "@eslint-community/eslint-comments/no-restricted-disable": [
        "error",
        "no-restricted-syntax",
      ],
      "no-restricted-syntax": [
        "error",
        {
          selector: "JSXIdentifier[name='dangerouslySetInnerHTML']",
          message: dangerousHtml,
        },
        {
          selector: "Identifier[name='dangerouslySetInnerHTML']",
          message: dangerousHtml,
        },
        {
          selector: "Literal[value='dangerouslySetInnerHTML']",
          message: dangerousHtml,
        },
      ],
    },
  },
  {
    files: ["**/*.js"],
    extends: [tseslint.configs.disableTypeChecked],
  },
]);
