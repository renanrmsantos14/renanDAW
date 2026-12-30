<p align="center"><img src="assets/brand/renandaw-icon.png" width="96" alt="Símbolo do renanDAW: três notas de Piano Roll subindo"></p>

# renanDAW

DAW aberta, nativa e leve, escrita em Rust, montada em volta de **Pattern, Piano Roll, Playlist e
Mixer**, e feita para uma IA operar junto com você.

> Pré-alfa. Pode mudar o formato de projeto sem aviso; guarde cópia do que importa.

## O que tem

- **Playlist:** linhas livres onde você posiciona os patterns.
- **Pattern e Piano Roll:** um pattern toca vários instrumentos; clicar num bloco abre as notas.
- **Mixer:** tela própria, com os efeitos do canal ao lado.
- **Plug-ins:** VST3, CLAP e VST2, cada um num processo separado, para um plug-in que cai não levar o
  projeto junto.
- **IA por MCP:** tudo na tela é um comando com nome, e a IA usa os mesmos comandos: notas, andamento,
  patterns, plug-ins, mixer e janelas. O que mexe em projeto, arquivo ou dispositivo pede sua
  confirmação antes.

## Baixar

Abra a última execução verde em **Actions** e pegue `renandaw-windows-x86_64` ou
`renandaw-linux-x86_64` em *Artifacts*. Android ainda não tem versão.

## Compilar

```sh
sudo apt-get install -y libasound2-dev pkg-config   # só no Linux
cargo build --release -p renandaw -p renandaw-cli -p renandaw-plugin-host -p renandaw-lua-runner
./target/release/renandaw
```

Os quatro programas precisam ficar na mesma pasta.

## Ligar uma IA

Em *Settings*, permita agentes. Depois aponte o cliente MCP para:

```sh
renandaw-cli mcp --attach
```

O renanDAW pergunta na tela antes de aceitar a conexão. Detalhes em [docs/mcp.md](docs/mcp.md).

## Documentação

[Arquitetura](docs/architecture.md) · [Comandos](docs/commands.md) · [CI e builds](docs/releasing.md) ·
[Roteiro](ROADMAP.md) · [Contribuir](CONTRIBUTING.md) · [Regras para agentes](AGENTS.md)

## Origem e licença

O renanDAW é uma versão modificada da [Suhina DAW](https://github.com/suhina-daw/suhina-daw), a partir
do commit `63a90d4`. Não é o projeto original nem é apoiado por ele. Licença GPL-3.0-or-later
([LICENSE](LICENSE)); créditos em [NOTICE](NOTICE) e [ATTRIBUTION.md](ATTRIBUTION.md).

FL Studio, Ableton Live, VST, ASIO e outros nomes são marcas dos seus donos, sem vínculo com este
projeto.
