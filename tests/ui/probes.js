/* Layout probes run in Chromium against the rendered fixture. */
async ({image, sparse}) => {
  const errors = [];
  const rects = {};
  const measured = {};
  function probe(name, selector, interactive = false) {
    const node = document.querySelector(selector);
    if (!node) {
      errors.push(name + " missing");
      return null;
    }
    const {x,y,width,height,right,bottom} = node.getBoundingClientRect();
    rects[name] = [x,y,width,height].map(Math.round);
    const visible = node.checkVisibility({opacityProperty:true,visibilityProperty:true});
    if (!visible || !width || !height || x < -1 || right > innerWidth+1 || y < -1 || bottom > innerHeight+1)
      errors.push(name + " hidden or outside viewport");
    if (interactive && !node.contains(document.elementFromPoint(x+width/2, y+height/2)))
      errors.push(name + " center not clickable");
    return {x,y,width,height,right,bottom,node};
  }
  const brand = probe("logo",".logo-container-jteMT");
  const home = probe("home",".nav-tab-button-tW6qT.selected",true);
  const search = probe("search",".search-bar-container-asfq1",true);
  const menu = probe("actions",".buttons-container-Oc5z1",true);
  const heading = probe("title","#heroLogo");
  const meta = probe("metadata","#heroMetaRow");
  const cta = probe("watch",".hero-overlay-button-watch",true);
  const arrows = probe("previous",".hero-control-btn",true);
  const rail = probe("continue",".continue-watching-row-ZiNSa .title-container-Mkwnq");
  function separate(a,b,label) {
    if (!a || !b) return;
    if (Math.min(a.right,b.right)-Math.max(a.x,b.x) > 1 &&
        Math.min(a.bottom,b.bottom)-Math.max(a.y,b.y) > 1)
      errors.push(label + " overlap");
  }
  for (const item of [brand,home,search,menu]) {
    separate(item,heading,"header and title");
    separate(item,cta,"header and watch");
  }
  separate(home,search,"tabs and search");
  separate(search,menu,"search and actions");
  separate(heading,meta,"title and metadata");
  separate(meta,cta,"metadata and watch");
  separate(cta,arrows,"watch and carousel");
  separate(cta,rail,"watch and continue");
  const posters = Array.from(document.querySelectorAll(".continue-watching-row-ZiNSa .poster-container-qkw48"),
    el=>el.getBoundingClientRect()).filter(box=>box.width);
  if (posters.length < 2) errors.push("missing posters");
  else {
    measured.posterGap = Math.round(posters[1].left-posters[0].right);
    measured.posterVisible = Math.round(Math.max(0,Math.min(posters[0].bottom,innerHeight)-posters[0].top));
    if (measured.posterGap < 5) errors.push("poster gap below 5px");
    if (measured.posterVisible < 32) errors.push("no usable poster area above fold");
  }
  if (cta && meta && sparse) {
    measured.emptyGap = Math.round(cta.y-meta.bottom);
    if (measured.emptyGap > 64) errors.push("empty plot reserves over 64px");
  }
  // Sample the rendered button fill, including composited alpha on the artwork.
  if (cta && cta.bottom < innerHeight && cta.y >= 0 && cta.width > 24) {
    const pixel = document.createElement("canvas").getContext("2d");
    const shot = new Image();
    shot.src = "data:image/png;base64," + image;
    await shot.decode();
    pixel.drawImage(shot, Math.round(cta.x+10), Math.round(cta.y+cta.height/2), 1,1,0,0,1,1);
    const background = pixel.getImageData(0,0,1,1).data;
    const label = [...cta.node.querySelectorAll("span")].find(el=>/\p{L}/u.test(el.innerText)) || cta.node;
    pixel.fillStyle = getComputedStyle(label).color;
    pixel.fillRect(0,0,1,1);
    const foreground = pixel.getImageData(0,0,1,1).data;
    function light(rgb) {
      return [.2126,.7152,.0722].reduce((acc,weight,i)=>{
        const c = rgb[i]/255;
        return acc + weight*(c <= .04045 ? c/12.92 : ((c+.055)/1.055)**2.4);
      },0);
    }
    const ratio = (light(background)+.05)/(light(foreground)+.05);
    measured.watchContrast = +Math.max(ratio,1/ratio).toFixed(2);
    if (measured.watchContrast < 4.5) errors.push("watch label contrast below 4.5");
  }
  return {errors,rects,measured};
}
