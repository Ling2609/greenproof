# 🧰 Tech Stack Overview

| Layer | Tech Used |
|-------|-----------|
| Frontend | React + Vite + TypeScript + TailwindCSS |
| Smart Contracts | Move on Sui Blockchain |

You can use [ShadCN/UI](https://ui.shadcn.com) for fast UI development. You may refer to the [documentation](https://ui.shadcn.com/docs/installation) for installation steps and guides on how to use the components.

# ✅ Prerequisites

Before contributing, make sure the following tools are installed:

| Tool | Why You Need It | Install Link |
|------|------------------|--------------|
| **Node.js & npm** | For installing frontend packages | [🔗 nodejs.org](https://nodejs.org/en/download) |
| **Git** | Clone the repo & version control | [🔗 git-scm.com](https://git-scm.com/downloads) |
| **VS Code** | Our recommended code editor | [🔗 vscode.dev](https://code.visualstudio.com/) |

# 🔌 VS Code Extensions (Recommended)

Install these via the Extensions tab (`⌘+Shift+X` or `Ctrl+Shift+X`):

| Extension | Description |
|-----------|-------------|
| `ESLint` | Linting support for cleaner code |
| `Prettier` | Auto-format your code beautifully |
| `React Snippets` | Faster React development |
| `Git Graph` | Visual git commit history |
| `Tailwind CSS IntelliSense` | Tailwind class name suggestions |
| `Sui Move Language Support` | Syntax highlighting for `.move` files |

You can explore more extensions as you need. <br>
p/s: carol has over 170+ extensions, can ask her 🤫

# ⚙️ Sui Smart Contract Setup

To work on the blockchain side:

| Tool | What It Does | Install / Check |
|------|--------------|------------------|
| `Rust` | Required to build Move contracts | [Install Rust](https://www.rust-lang.org/tools/install) |
| `CMake` | Builds some Rust deps | `winget install kitware.cmake` (Windows) |
| `Sui CLI` | For deploying/testing Move code | [Sui Install Guide](https://docs.sui.io/build/install) |
| `Sui Wallet Extension` | Lets users sign transactions | [Install Wallet](https://chromewebstore.google.com/detail/sui-wallet/opcgpfmipidbgpenhmajoajpbobppdil) |

After install, test:
```bash
sui --version
cargo --version
```

# 💡 Common Errors & Fixes

| ❌ Error | 💡 Reason | ✅ Fix |
|--------|--------|------|
| `TransactionBlock` not assignable | SDK version mismatch | Use `@mysten/sui` v1+ and the updated `Transaction` format |
| `E404 @suiet/wallet-lit` | Typo in package name | Use `@suiet/wallet-kit` instead |
| `module is not defined` | CommonJS used in ESM project | Rename `.js` to `.mjs`, use `export default` syntax |
| `tailwindcss not found` | Tailwind CSS v4 setup has changed | Set up with PostCSS and import Tailwind in CSS (`@import "tailwindcss"`) |
| `@mysten/wallet-kit` missing | Inconsistent wallet libraries | Use and standardize on `@suiet/wallet-kit` across your project |

> If the issue still persists, feel free to ask for help in the group.

# 📂 Common Frontend Folders

| Folder         | Description                                                                 |
|----------------|-----------------------------------------------------------------------------|
| `public/`      | Static assets that do not get bundled (e.g., images, icons, manifest).     |
| `assets/`      | Project images, fonts, logos used in components or styling.                |
| `components/`  | Reusable UI elements (buttons, cards, modals, navbars, etc).               |
| `hooks/`       | Custom React logic using `useState`, `useEffect`, etc.                     |
| `pages/`       | Top-level routes or pages (if you use a router).                           |
| `styles/`      | Global styles, custom themes, or Tailwind utilities.                       |
| `types/`       | TypeScript interfaces, types, and models.                                  |

# 📂 Common Backend Folders

| Folder         | Description                                                                 |
|----------------|-----------------------------------------------------------------------------|
| `contracts/`   | Smart contracts (e.g. `.move` files for Sui blockchain).                    |
| `scripts/`     | Deployment scripts, testing scripts, blockchain calls via CLI or SDK.       |
| `sui.config/` or `.sui/` | Sui project configuration, dependencies, and settings.           |
| `src/`         | (Optional) For backend APIs if using Node.js (e.g., `src/index.ts`).        |
| `tests/`       | Smart contract or backend unit/integration tests.                           |
| `types/`       | Custom TypeScript types for backend or Sui client SDK.                      |
| `lib/`         | Helper functions for interacting with smart contracts or blockchain.        |
| `migrations/`  | (If applicable) Scripts for state updates or deployments.                   |
| `build/`       | Auto-generated compiled artifacts, like `.mv` files for Sui.                |
| `.env`         | Environment variables (e.g., API keys, wallet addresses).                   |
| `node_modules/`| Installed npm packages. Auto-generated by `npm install`.                    |
| `package.json` | Lists dependencies, scripts, and project metadata.                          |
