// No site local os links são diretos. No pacote de publicação cada arquivo é
// dividido em partes menores que o limite do provedor de hospedagem.
(() => {
  const meta = document.getElementById('pacotes');
  const arquivos = meta ? JSON.parse(meta.textContent) : {};
  const plataforma = navigator.userAgentData?.platform || navigator.userAgent;
  const android = /Android/i.test(plataforma);
  const principal = android ? 'apk' : /Windows/i.test(plataforma) ? 'exe' : null;
  let topo = document.getElementById('baixar-topo');
  if (principal) {
    const alvo = document.getElementById(principal);
    if (android) alvo.parentElement.parentElement.prepend(alvo.parentElement);
    if (alvo.tagName === 'A') {
      topo.href = alvo.href;
      topo.download = alvo.download;
    } else {
      const botao = document.createElement('button');
      botao.type = 'button';
      botao.id = topo.id;
      botao.className = topo.className;
      botao.textContent = topo.textContent;
      topo.replaceWith(botao);
      topo = botao;
    }
    topo.setAttribute('aria-label', alvo.textContent.trim());
  }

  async function parte(url, tamanho, progresso) {
    for (let tentativa = 1; ; tentativa++) {
      const controle = new AbortController();
      let prazo;
      const renovar = () => {
        clearTimeout(prazo);
        prazo = setTimeout(() => controle.abort(), 45000);
      };
      try {
        renovar();
        const resposta = await fetch(url, {
          signal: controle.signal, cache: tentativa === 1 ? 'default' : 'reload'
        });
        if (!resposta.ok) throw new Error('HTTP ' + resposta.status);
        const leitor = resposta.body.getReader();
        let n = 0;
        const blocos = [];
        for (;;) {
          const { done, value } = await leitor.read();
          if (done) break;
          renovar();
          n += value.length;
          if (n > tamanho) throw new Error('Parte maior que a esperada');
          blocos.push(value);
          progresso(n);
        }
        if (n !== tamanho) throw new Error('Parte incompleta');
        return new Blob(blocos);
      } catch (erro) {
        controle.abort();
        progresso(0);
        if (tentativa === 3) throw erro;
        await new Promise(resolve => setTimeout(resolve, 600 * tentativa));
      } finally {
        clearTimeout(prazo);
      }
    }
  }

  for (const [id, arquivo] of Object.entries(arquivos)) {
    const botao = document.getElementById(id);
    const texto = botao.querySelector('span');
    const original = texto.textContent;
    const controles = id === principal ? [botao, topo] : [botao];
    const info = document.getElementById(id + '-info');
    const detalhes = info.textContent;
    info.setAttribute('role', 'status');
    let ocupado = false, restaurar, recarregar = false;
    function rotulo(grande, curto) {
      texto.textContent = grande;
      if (id === principal) topo.textContent = curto;
    }
    async function baixar() {
      if (ocupado) return;
      ocupado = true;
      clearTimeout(restaurar);
      info.textContent = detalhes;
      for (const c of controles) c.setAttribute('aria-busy', 'true');
      let anterior = -1;
      const lidos = arquivo.partes.map(() => 0);
      function progresso(i, n) {
        lidos[i] = n;
        const total = lidos.reduce((a, b) => a + b, 0);
        const pc = Math.min(99, Math.floor(total * 100 / arquivo.tamanho));
        if (pc === anterior) return;
        anterior = pc;
        rotulo('Baixando ' + pc + '%', pc + '%');
        for (const c of controles) c.style.setProperty('--feito', pc + '%');
      }
      try {
        progresso(0, 0);
        const blocos = [];
        for (const [i, item] of arquivo.partes.entries()) {
          const url = recarregar ? item.url + '?repetir=' + Date.now() : item.url;
          blocos.push(await parte(url, item.tamanho, n => progresso(i, n)));
        }
        rotulo('Conferindo…', '99%');
        const tudo = new Blob(blocos, { type: arquivo.tipo });
        const hash = await crypto.subtle.digest('SHA-256', await tudo.arrayBuffer());
        const sha = [...new Uint8Array(hash)].map(x => x.toString(16).padStart(2, '0')).join('');
        if (tudo.size !== arquivo.tamanho || sha !== arquivo.sha256) throw new Error('Arquivo diferente do original');
        const link = document.createElement('a');
        link.href = URL.createObjectURL(tudo);
        link.download = arquivo.nome;
        document.body.append(link);
        link.click();
        link.remove();
        setTimeout(() => URL.revokeObjectURL(link.href), 60000);
        recarregar = false;
        rotulo('Download pronto', 'Pronto');
        restaurar = setTimeout(() => rotulo(original, 'Baixar'), 4500);
      } catch (erro) {
        console.warn('Download', arquivo.nome, erro);
        recarregar = true;
        rotulo('Tentar de novo', 'Tentar');
        info.textContent = location.protocol === 'file:'
          ? 'Abra a página publicada para baixar.'
          : 'Não foi possível conferir o ' + id.toUpperCase() + '. Tente novamente.';
      } finally {
        ocupado = false;
        for (const c of controles) {
          c.removeAttribute('aria-busy');
          c.style.removeProperty('--feito');
        }
      }
    }
    for (const c of controles) c.addEventListener('click', baixar);
  }
})();
