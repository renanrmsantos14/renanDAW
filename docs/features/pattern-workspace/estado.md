---
description: Estado da feature da área de patterns - etapa, decisões, tarefas e pendências
read_when: retomar a área de patterns, em que etapa estamos, próximo passo, Go
type: system
status: draft
last_verified: 2026-12-30
---

# Área de patterns

- Objetivo: refazer Piano Roll, Patterns, Mixer e Playlist com fluxo e atalhos familiares e visual moderno próprio
- Pronto quando: as quatro telas com antes/depois no app e CI verde
- Fora do escopo: comandos da IA que já existem, confirmação "Allow this action?", workflows, scripts de pacote, Cargo.lock, Launcher e Arrangement
- Nível: 2 (várias telas)
- Etapa: 7 de 7 Entregar
- Próximo passo: merge em sequência de Patterns, Mixer, Piano Roll e Playlist, cada um com CI verde (autorizado por Renan em 30/12/2026); depois ouvir num computador com áudio e fechar C3, C8, C11, C12 e C13
- PRs: [#5 Patterns](https://github.com/renanrmsantos14/renanDAW/pull/5), [#6 Mixer](https://github.com/renanrmsantos14/renanDAW/pull/6), [#7 Piano Roll](https://github.com/renanrmsantos14/renanDAW/pull/7), [#8 Playlist](https://github.com/renanrmsantos14/renanDAW/pull/8) · plano em [renanDAW#3](https://github.com/renanrmsantos14/renanDAW/pull/3)
- Protótipo: [`prototipo.html`](prototipo.html)
- Conceito: mesmo mapa, outra pintura · o pattern é a peça central: escolhe, desenha, espalha, mixa
- Direção: produtor no notebook ou monitor, à noite; cor contida, vinda do conteúdo; densidade alta; assinatura: o pattern com a mesma cor nas quatro janelas
- Go: 30/12/2026 00:12 por Renan
- PROD: não se aplica
- Atualizado: 30/12/2026 10:28

## Decisões

| Data | Decisão | Por quê | Quem decidiu |
|---|---|---|---|
| 29/12/2026 | Estrutura e fluxo familiares, só o visual é novo | uso imediato sem reaprender | Renan |
| 29/12/2026 | Janelas soltas na abertura | preferência dele, contra a sugestão de tudo encaixado | Renan |
| 29/12/2026 | Uma branch e um PR por tela | revisão menor | Renan |
| 29/12/2026 | Visual novo como tema próprio, padrão | mantém os temas atuais | Renan, no Go |
| 30/12/2026 | Sair da área de patterns desliga o modo Pattern | senão o Arrangement tocaria só um pattern sem mostrar isso | Assumido |
| 29/12/2026 | Só comandos novos ou parâmetro extra; nenhum atual muda | tocar só o pattern e editar pattern solto não existem hoje | Renan, no Go |

## Tarefas e provas

| # | Tarefa | Depende de | Cenários | Modelo | Feita |
|---|---|---|---|---|---|
| 1 | PR Patterns: emenda da ADR 0009 e brief; tema novo | — | C11, C12 | Opus | tema no app, print; testes de tema e Configurações passam |
| 2 | PR Patterns: janelas soltas e atalhos (tela: design-ui) | 1 | C1, C2 | Opus | app aberto: abre na Playlist, F6/F7/F9, mover, redimensionar e reabrir, com prints; 16 testes em `workspace.rs`; suíte da UI passa |
| 3 | PR Patterns: tocar só o pattern (motor e `transport.setPatternMode`) | — | C3, C13 | Opus | testes novos em `pattern_mode.rs` (sessão) e `pattern_mode` (motor) passam; o botão entrou na tarefa 5 |
| 4 | PR Patterns: `pattern.rename`, `pattern.setLength`, `note.*` por pattern | — | C4, C13, C14 | Sonnet | `cargo test -p renandaw-session` passa, com testes novos em `pattern_notes.rs` |
| 5 | PR Patterns: seletor, Pattern/Song e Channel Rack (tela: design-ui) | 2, 3, 4 | C3, C4, C5 | Sonnet | app aberto com ajustes novos, prints; `crates/ui/tests/pattern_workspace.rs`; suíte da UI passa |
| 6 | PR Piano Roll: janela própria e gestos (tela: design-ui) | 2, 4 | C6, C7, C14 | Sonnet | app aberto: desenhar, apagar com botão direito, Alt+roda, atalhos e maximizar, com prints; testes de `piano_roll_window` e suíte da UI passam |
| 7 | PR Playlist: `pattern.setEnabled` e `lane.rename` | — | C8, C13 | Sonnet | testes novos da sessão passam |
| 8 | PR Playlist: ferramentas, seletor lateral, clips (tela: design-ui) | 2, 7 | C8, C9 | Sonnet | app aberto: pintar, cortar, deslizar, mutar, selecionar, apagar, bloco aceso ao tocar, com prints; `playlist_tools.rs` e suíte da UI passam; falta ouvir |
| 9 | PR Mixer: faixas altas e painel de efeitos (tela: design-ui) | 2 | C10 | Sonnet | app aberto: reordenar, remover, medidores ao vivo e janela baixa, com prints; `crates/ui/tests/mixer_view.rs`; suíte da UI passa |

Prova de cada tela: app aberto na VM com o projeto demo, print antes/depois, e testes de `crates/ui/tests`.

## Pendências e fora de escopo
- Áudio e automação dentro da Playlist
- Knob de mix para plug-in sem esse parâmetro (exige motor)
- Janelas fora da janela principal
- A IA não lê quais patterns da Playlist estão mudos (`pattern.list` não informa)
- Reabrir o app não lembra o pattern aberto no Piano Roll
- Em modo Pattern, adicionar pelo atalho rápido ou pelo navegador usa o tempo do pattern, não o da música
- Ligar uma saída de áudio durante o modo Pattern perde o ponto da música
- `docs/commands.md` fica defasado: nenhum workflow deste repositório o regenera
- A bateria do demo está muda: o estado salvo dos samplers em `demo/demo.renandaw` tem o cabeçalho antigo

## Retro
-
