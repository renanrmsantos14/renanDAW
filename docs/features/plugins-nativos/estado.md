---
description: State of the work that makes the built-in devices lighter and measures and improves their sound - contract, decisions, tasks and proofs
read_when: built-in device quality, plugins nativos, subtractive CPU, aliasing, true peak, reverb CPU, estado da feature
type: plan
status: current
last_verified: 2026-12-30
---

# Plugins nativos: mais leves e com som medido

- Objetivo: plugins nativos mais leves e com qualidade medida
- Pronto quando: o Subtractive gastar pelo menos 30% menos CPU no projeto real (meta, não garantida) e cada melhoria de som tiver medição e áudio de antes e depois
- Fora do escopo: sintetizador wavetable, biblioteca de sons e visual dos plugins
- Nível: 2 (vários plugins e várias sessões)
- Etapa: 5 de 7 Construir
- Próximo passo: gerar o áudio de antes e depois do item 5 · sozinho
- Branch e PR: item 1 em [#9](https://github.com/renanrmsantos14/renanDAW/pull/9) (mergeado); item 5 em [#10](https://github.com/renanrmsantos14/renanDAW/pull/10) (mergeado); item 6 em [#11](https://github.com/renanrmsantos14/renanDAW/pull/11) (mergeado); item 7 em [#12](https://github.com/renanrmsantos14/renanDAW/pull/12) (mergeado); item 8 em `perf/saturacao-mais-leve`
- Protótipo: sem protótipo
- Go: 30/12/2026 10:07 por Renan (card "Os 5 itens, nessa ordem")
- PROD: ainda não
- Atualizado: 31/12/2026 19:37

## Decisões
| Data | Decisão | Por quê | Quem decidiu |
|---|---|---|---|
| 30/12/2026 | Cinco itens, um PR por item, nesta ordem: Subtractive, agudos, EQ, Limiter, Reverb | O Subtractive é 88% do custo do áudio no projeto medido | Renan |
| 30/12/2026 | Projetos antigos mantêm o som atual; o modo novo vale para plugins novos | Abrir um projeto pronto não pode mudar a mixagem | Renan |
| 30/12/2026 | O item 1 não muda nenhum bit do som | Permite provar o ganho comparando os arquivos exportados | Renan Code |
| 30/12/2026 | O Reverb passa na frente dos itens 2 a 4 | É o plugin mais caro (cerca do dobro do Subtractive) e o Renan pediu para otimizar os que mais consomem | Renan |
| 30/12/2026 | Só documentação pública, medição e escuta como referência | Regra clean-room do projeto | Renan Code |

## Tarefas e provas
| # | Tarefa | Depende de | Cenários (IDs da spec) | Modelo | Feita |
|---|---|---|---|---|---|
| 1 | Subtractive mais leve, som idêntico | — | C1, C2, C3 | Opus | sim: −42% no projeto real, arquivo idêntico |
| 2 | Agudos mais limpos no Subtractive | 1 | C4, C5 | Opus | não |
| 3 | Curva do EQ fiel perto do limite dos agudos | — | C5, C6 | Opus | não |
| 4 | Limiter com teto em true peak | — | C5, C7 | Opus | não |
| 5 | Reverb mais leve | — | C8 | Opus | −30% de CPU na bancada, som idêntico bit a bit; falta o áudio de antes e depois |
| 6 | Cordas mais leves, som idêntico | — | C9 | Opus | −17% a −19% de CPU na bancada, som idêntico bit a bit; mergeado no #11 |
| 7 | Multiband mais leve, som idêntico | — | C10 | Opus | −31% de CPU na bancada com os ajustes de fábrica, som idêntico bit a bit; mergeado no #12 |
| 8 | Saturator, Overdrive e Vinyl Distortion mais leves, som idêntico | — | C11 | Opus | −30% de CPU na soma dos 16 casos da bancada, som idêntico bit a bit; PR próprio |

## Pendências e fora de escopo
- `renandaw-cli render` estoura a pilha no Windows: PR próprio.
- Vinyl Distortion: trocar o Pinch de mono para estéreo durante o som pode dar um clique no lado direito (apontado em revisão, não medido; já era assim antes do item 8): PR próprio.

## Retro
-
