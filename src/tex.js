// Textures lues au lancement dans le cache d'Horizon (route /tex/), jamais embarquees.
const TEXMAP={"Village": ["entity/villager/villager", 8, 8, 8, 8], "Forteresse (portail End)": ["item/ender_eye"], "Salle des épreuves": ["item/trial_key"], "Manoir": ["item/totem_of_undying"], "Monument océanique": ["block/sea_lantern"], "Avant-poste pillard": ["entity/illager/pillager", 8, 8, 8, 8], "Pyramide du désert": ["block/chiseled_sandstone"], "Temple de la jungle": ["block/mossy_cobblestone"], "Igloo": ["block/snow"], "Cabane de sorcière": ["block/dark_oak_planks"], "Ruines de sentier": ["item/brush"], "Portail en ruine": ["block/crying_obsidian"], "Épave": ["item/filled_map"], "Ruines sous-marines": ["block/prismarine_bricks"], "Trésor enterré": ["item/heart_of_the_sea"], "Mine abandonnée": ["block/oak_planks"], "Camp abandonné": ["block/hay_block_side"], "Forteresse du Nether": ["block/nether_bricks"], "Vestige de bastion": ["block/gilded_blackstone"], "Cité de l’End": ["block/purpur_block"], "Cité antique": ["item/soul_lantern"]};
const TEX={};
for(const k of ["block/chiseled_sandstone", "block/crying_obsidian", "block/dark_oak_planks", "block/gilded_blackstone", "block/hay_block_side", "block/mossy_cobblestone", "block/nether_bricks", "block/oak_planks", "block/prismarine_bricks", "block/purpur_block", "block/sea_lantern", "block/snow", "entity/illager/pillager", "entity/villager/villager", "item/brush", "item/ender_eye", "item/filled_map", "item/heart_of_the_sea", "item/soul_lantern", "item/totem_of_undying", "item/trial_key"]){const im=new Image();im.onload=()=>{TEX[k]=im;texReady()};im.src='/tex/'+k+'.png'}
function glyph(g,k,x,y,u,col){
 g.save();g.translate(x,y);g.scale(u,u);g.lineWidth=.12;g.strokeStyle='#222';
 const P=(pts,fill)=>{g.beginPath();pts.forEach((p,i)=>i?g.lineTo(p[0],p[1]):g.moveTo(p[0],p[1]));g.closePath();g.fillStyle=fill;g.fill();g.stroke()};
 const R=(a,b,w,h,fill)=>{g.fillStyle=fill;g.fillRect(a,b,w,h);g.strokeRect(a,b,w,h)};
 switch(k){
 case 'V':R(-.45,-.05,.9,.5,'#c98f5a');P([[-.55,-.05],[0,-.5],[.55,-.05]],'#8a4b2a');R(-.1,.15,.2,.3,'#4a2b14');break;
 case 'F':R(-.5,-.5,1,1,'#2d3b2d');g.beginPath();g.arc(0,0,.3,0,7);g.fillStyle='#7bd88f';g.fill();g.stroke();g.beginPath();g.arc(0,0,.12,0,7);g.fillStyle='#111';g.fill();break;
 case 'C':R(-.35,-.5,.7,.15,'#555');R(-.3,-.35,.6,.7,'#1fb6c9');R(-.18,-.2,.36,.4,'#d9ffff');break;
 case 'E':R(-.5,-.5,1,1,'#c8742f');R(-.35,-.35,.7,.7,'#e9a05c');g.beginPath();g.moveTo(0,-.35);g.lineTo(0,.35);g.moveTo(-.35,0);g.lineTo(.35,0);g.stroke();break;
 case 'M':R(-.5,-.1,1,.6,'#7a4a2a');P([[-.55,-.1],[0,-.55],[.55,-.1]],'#d33');R(-.15,.1,.3,.4,'#222');break;
 case 'O':P([[0,-.5],[.5,0],[0,.5],[-.5,0]],'#3b8fe0');g.beginPath();g.arc(0,0,.15,0,7);g.fillStyle='#bfe4ff';g.fill();break;
 case 'P':R(-.25,-.5,.5,1,'#5a5a5a');R(-.4,-.5,.8,.18,'#333');R(-.08,-.1,.16,.3,'#111');break;
 case 'D':P([[-.55,.45],[0,-.5],[.55,.45]],'#e7c46a');R(-.1,.15,.2,.3,'#6a4a1a');break;
 case 'J':P([[-.55,.45],[-.3,-.1],[-.1,-.1],[0,-.5],[.1,-.1],[.3,-.1],[.55,.45]],'#5da05d');break;
 case 'I':g.beginPath();g.arc(0,.3,.5,Math.PI,0);g.closePath();g.fillStyle='#fff';g.fill();g.stroke();R(-.1,.15,.2,.15,'#444');break;
 case 'S':R(-.4,0,.8,.45,'#6b5a2e');P([[-.5,0],[0,-.45],[.5,0]],'#3d6a2d');break;
 case 'R':R(-.4,-.5,.8,1,'#7a2fb5');R(-.22,-.35,.44,.7,'#111');break;
 case 'é':P([[-.5,0],[.5,0],[.35,.4],[-.35,.4]],'#8a5a2a');R(-.05,-.5,.1,.5,'#4a2b14');P([[.05,-.45],[.4,-.2],[.05,-.1]],'#eee');break;
 case 'u':R(-.5,-.2,.35,.65,'#667');R(.1,-.4,.35,.85,'#778');break;
 case '$':R(-.5,-.3,1,.7,'#a97a2a');R(-.5,-.3,1,.2,'#d6a640');R(-.08,-.05,.16,.2,'#ffe58a');break;
 case 'm':R(-.5,-.4,1,.8,'#7a5a35');g.beginPath();g.moveTo(-.5,-.1);g.lineTo(.5,-.1);g.moveTo(-.5,.15);g.lineTo(.5,.15);g.stroke();break;
 case 'a':P([[-.5,.4],[0,-.45],[.5,.4]],'#c9a35a');R(-.1,.05,.2,.35,'#222');break;
 case 'T':R(-.45,-.4,.9,.8,'#b08050');R(-.25,-.2,.5,.4,'#7a5530');break;
 default:g.beginPath();g.arc(0,0,.4,0,7);g.fillStyle=col;g.fill();g.stroke();}
 g.restore();
}
