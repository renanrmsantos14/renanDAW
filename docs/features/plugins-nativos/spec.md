---
description: Acceptance scenarios for lighter built-in devices with measured sound - Subtractive CPU, aliasing, EQ curve near Nyquist, true-peak limiting, reverb CPU
read_when: built-in device quality, plugins nativos, acceptance scenarios, subtractive CPU, aliasing, EQ cramping, true peak limiter, reverb CPU
type: plan
status: current
last_verified: 2026-12-30
---

# Spec · Plugins nativos: mais leves e com som medido

- Projeto: feature avulsa
- Objetivo: plugins nativos mais leves e com qualidade medida
- Fora do escopo: sintetizador wavetable, biblioteca de sons e visual dos plugins

## Cenários de aceite

| ID | Cenário (ação → resultado) | Estado | Prova |
|---|---|---|---|
| C1 | Exportar o projeto real com a versão nova → o Subtractive gasta pelo menos 30% menos CPU | passou | projeto real, pacotes do CI do #4 e do #9: −42% no Subtractive e −35% no projeto inteiro |
| C2 | Exportar o mesmo projeto nas duas versões → arquivos idênticos | passou | projeto real exportado pelos pacotes do #4 e do #9: arquivos idênticos |
| C3 | Ligar ou desligar uma modulação com a nota soando → o som não muda pelo que deixou de ser calculado | passou (local) | teste `skipping_unheard_modulation_never_changes_the_sound` |
| C4 | Tocar notas agudas num Subtractive novo → menos frequências falsas (aliasing), medidas em dB | pendente | — |
| C5 | Abrir um projeto salvo antes da mudança → o som é o mesmo de antes | pendente | — |
| C6 | Reforçar 16 kHz num EQ novo → a curva medida segue a desenhada até perto do limite | pendente | — |
| C7 | Limitar um áudio num Limiter novo → o true peak medido não passa do teto | pendente | — |
| C8 | Usar o Reverb → menos CPU, com áudio de antes e depois | em andamento | −30% de CPU na bancada (10 ajustes) e som idêntico bit a bit em 400 configurações; falta o áudio de antes e depois |
| C9 | Tocar Violin, Viola, Cello ou Double Bass → menos CPU, com o som idêntico | em andamento | −17% a −19% de CPU na bancada (17 casos) e som idêntico bit a bit em 240 sequências; mergeado no #11; falta usar no app |
| C10 | Usar o Multiband → menos CPU, com o som idêntico | em andamento | −31% de CPU na bancada com os ajustes de fábrica, −5% com compressão pesada para cima e para baixo; som e medidores idênticos bit a bit em 400 configurações; mergeado no #12; falta usar no app |
| C11 | Usar Saturator, Overdrive ou Vinyl Distortion → menos CPU, com o som idêntico | em andamento | Na bancada: Overdrive −56% a −57%, Vinyl −30% a −47%, Saturator −17% a −38% (16 casos); som idêntico bit a bit em 600 configurações; falta usar no app |

## Dados e schema
Os itens 2, 3 e 4 precisam gravar no projeto qual modo o plugin usa; ausência do campo quer dizer som antigo.

## Quem depende do que muda
- `renandaw-dsp`: só o Subtractive toca com `Adsr`, `SynthFilter` e `Oscillator`; nenhum outro instrumento serve de prova. A prova é dos testes do próprio `renandaw-dsp` e do Subtractive.
- Painel do Subtractive (`crates/ui`, `device_canvas`): desenha as formas de onda e o envelope cíclico com `oscillator::sample` e `cycling`, que agora usam `wrap_into`.
- Predefinições do Subtractive: mantêm o som atual (C5).

## Irreversível
nada
