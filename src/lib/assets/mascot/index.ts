import angry from "./angry.webp";
import blowingBubble from "./blowing-bubble.webp";
import cheering from "./cheering.webp";
import confused from "./confused.webp";
import crying from "./crying.webp";
import facingAway from "./facing-away.webp";
import huggingHeart from "./hugging-heart.webp";
import idea from "./idea.webp";
import nervous from "./nervous.webp";
import peekCurious from "./peek-curious.webp";
import peekHappy from "./peek-happy.webp";
import peekHappyAnim from "./peek-happy-anim.webp";
import peekWall from "./peek-wall.webp";
import rushing from "./rushing.webp";
import shyLove from "./shy-love.webp";
import sleeping from "./sleeping.webp";
import sparklingJoy from "./sparkling-joy.webp";
import surprised from "./surprised.webp";
import tired from "./tired.webp";
import tiredCompact from "./tired-compact.webp";

export const MASCOT = {
  angry,
  "blowing-bubble": blowingBubble,
  cheering,
  confused,
  crying,
  "facing-away": facingAway,
  "hugging-heart": huggingHeart,
  idea,
  nervous,
  "peek-curious": peekCurious,
  "peek-happy": peekHappy,
  "peek-happy-anim": peekHappyAnim,
  "peek-wall": peekWall,
  rushing,
  "shy-love": shyLove,
  sleeping,
  "sparkling-joy": sparklingJoy,
  surprised,
  tired,
  "tired-compact": tiredCompact,
} as const;

export type MascotExpression = keyof typeof MASCOT;
