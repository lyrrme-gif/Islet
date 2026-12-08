# NOTES: what each file is (in plain words)

Updated every phase. Written for someone who is learning, so nothing is skipped.

## Phase 0: the setup

### The tools
- **Node.js**: lets us run JavaScript tools on the PC (not only in a browser).
- **npm**: Node's tool that downloads other tools ("packages") and runs our commands.
- **Vite** (version 8): our dev tool. It serves the page while we work and reloads it when we save. The command `npm run dev` starts it, and the page opens at http://localhost:5173.
- **TypeScript** (version 7): JavaScript plus "types". The checker (tsc) warns us about mistakes before the code runs, for example using a box that might not exist.

### The commands (`npm run ...`)
- `npm run dev`: starts Vite so we can see the page. Stop it with Ctrl+C.
- `npm run check`: runs the TypeScript checker only. It prints nothing if everything is fine.
- `npm run build`: checks, then makes the finished page in a `dist` folder. We do not need it yet.

### The files
- **package.json**: the project's ID card. JSON files cannot hold comments, so here it is line by line:
  - `"name": "lyrrs-notch"`: the project's name. It has no apostrophe because npm does not allow one.
  - `"private": true`: never publish this to the public npm website by accident.
  - `"version": "0.0.0"`: the project's version number; we do not use it.
  - `"type": "module"`: our files use the modern `import ... from` style.
  - `"scripts"`: the short names for commands (see above). `"dev": "vite"` means `npm run dev` runs Vite.
  - `"devDependencies"`: the tools we downloaded (typescript and vite). "dev" means they help us build, they are not part of the finished page. The `^` means "this version or a newer compatible one".
- **package-lock.json**: written by npm. It remembers the exact version of every downloaded tool so the project installs the same way everywhere. We never edit it by hand.
- **node_modules/** (folder): where npm puts the downloaded tools. It is big, it can always be recreated with `npm install`, and git ignores it.
- **tsconfig.json**: the rules for the TypeScript checker. Every line has a comment.
- **.gitignore**: tells git which things not to save (node_modules, dist, the Rust build folder).
- **index.html**: the page itself. It has an empty box `<div id="app">` (the island will go there) and loads the style and the script.
- **src/main.ts**: our code. For now it only finds the empty box and prints a message in the console (press F12 in the browser to see it).
- **src/style.css**: the look. For now only a light blue-grey background, so a black island will be easy to see.
- **PLAN.md**: the phases and the decisions.
- **HANDOFF.md**: the rules for working across several Claude accounts, and the live task notes.
- **NOTES.md**: this file.