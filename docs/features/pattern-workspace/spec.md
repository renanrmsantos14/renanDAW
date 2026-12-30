---
description: Cenários de aceite da nova área de patterns (Playlist, Channel Rack, Piano Roll e Mixer em janelas soltas)
read_when: aceite da área de patterns, pattern workspace, cenários, antes e depois das quatro telas
type: spec
status: draft
last_verified: 2026-12-30
---

# Spec · Área de patterns

- Projeto: feature avulsa
- Objetivo: refazer Piano Roll, Patterns, Mixer e Playlist com fluxo e atalhos familiares e visual moderno próprio
- Fora do escopo: comandos da IA que já existem, confirmação "Allow this action?", workflows, scripts de pacote, Cargo.lock, Launcher e Arrangement

Comportamento completo: [`docs/spec/ui-pattern-workspace.md`](../../spec/ui-pattern-workspace.md).

## Cenários de aceite

| ID | Cenário (ação → resultado) | Estado | Prova |
|---|---|---|---|
| C1 | Abrir projeto novo → Playlist ocupa a área; F6, F7 e F9 abrem as outras por cima | passou | app aberto com ajustes novos, print; `crates/ui/tests/workspace.rs` |
| C2 | Mover, redimensionar e fechar janelas, reabrir o app → tudo volta onde estava; Ctrl+Shift+H restaura | passou | app fechado e reaberto, prints; `crates/ui/tests/workspace.rs` |
| C3 | Trocar Pattern/Song (L) → toca só o pattern escolhido em loop, ou a Playlist | em andamento | motor, comando e tela com teste; falta ouvir num computador com som |
| C4 | F4, F2, + e − → cria, renomeia e troca o pattern, sem abrir menu | passou | app aberto, print; `crates/ui/tests/pattern_workspace.rs` |
| C14 | Criar pattern com F4 e abrir com F7, sem colocar na Playlist → desenha e ouve as notas | passou | app aberto (Xvfb): F4, F7, desenhar e tocar; a saída de áudio gravada deixa de ser silêncio; ninguém ouviu em caixa de som |
| C5 | Clicar passos no Channel Rack → esquerdo liga, direito desliga, arrastar pinta | passou | `crates/ui/tests/pattern_workspace.rs` |
| C6 | Desenhar no Piano Roll → esquerdo cria com o último comprimento, borda estica, direito apaga | passou | app aberto (Xvfb): desenhar, esticar pela borda, apagar arrastando com o direito, um Ctrl+Z por gesto; `crates/ui/tests/piano_roll_window.rs` |
| C7 | Piano Roll aberto em janela própria → grade e velocity inteiros; notas das outras faixas ao fundo; nenhuma função atual some | passou | app aberto (Xvfb), prints em 1440x900 e maximizada; `cargo test -p renandaw-ui --test main piano_roll` |
| C8 | Na Playlist, pintar, cortar, deslizar, mutar, selecionar e apagar patterns → muda e soa igual ao que se vê; um desfazer por gesto | em andamento | gestos feitos no app aberto, um desfazer por gesto, prints; `crates/ui/tests/window/playlist_tools.rs`; falta ouvir num computador com som |
| C9 | Duplo clique num pattern da Playlist → abre no Piano Roll | passou | duplo clique no app aberto, print; `crates/ui/tests/window/playlist.rs` |
| C10 | Abrir o Mixer → faixas usam a altura toda, cor da faixa visível, efeitos da selecionada à direita | passou | app no Xvfb com `demo/demo.renandaw`; `tests/mixer_view.rs`; skill `verificar-mixer` |
| C11 | Olhar as quatro telas → visual do protótipo aprovado: grafite neutro, divisória fina, cabeçalho numa linha, cor vinda do conteúdo | em andamento | — |
| C12 | Miniatura das quatro telas → ninguém confunde com outro produto | em andamento | — |
| C13 | IA usar um comando atual → mesmo nome, mesmo resultado, mesma confirmação | pendente | — |

## Dados e schema
Formato do projeto não muda: "pattern mutado" e "nome da linha" já existem no modelo.
Comandos novos: `transport.setPatternMode`, `pattern.rename`, `pattern.setLength`, `pattern.setEnabled` e `lane.rename`;
e, para a Playlist mexer em vários patterns num só desfazer e deslizar o conteúdo, `pattern.placeMany`,
`pattern.moveMany`, `pattern.remove` e `pattern.slip`.
Os `note.*` passam a aceitar também `pattern` no lugar de `clip`; quem usa `clip` não percebe diferença.

## Quem depende do que muda
- Atalhos: F2 (cor) e F9 (gravar) mudam de função; os testes deles mudam junto.
- Lista de comandos vista pela CLI e pela IA: ganha nove itens (C13).
- Tema: o visual novo entra como tema próprio e vira o padrão, então Launcher e Arrangement mudam de cor, não de estrutura. Os temas atuais ficam.

## Irreversível
nada
