import test from 'node:test';
import assert from 'node:assert/strict';
import {catalog, parts, imageURL} from '../public/emotes.mjs';

const dance = {name:'Dance',imageUrl:'https://cdn.7tv.app/emote/123/4x.gif',type:'7TVChannel'};
const pet = {...dance,name:'PETPET',zeroWidth:true};
const native = {Name:'Dance',ImageUrl:'https://static-cdn.jtvnw.net/emoticons/v2/123/default/dark/3.0'};
const map = catalog({sevenTvEmotes:[dance,pet],userEmotes:[{...dance,type:'twitch_subscriptions'}]});

test('channel catalog is case sensitive, token based, and keeps zero-width metadata',()=>{
  const result = parts('dance Dance PETPET Dance! https://site/Dance', [],map);
  assert.equal(result[0],'dance');
  assert.equal(result[2].type,'7TVChannel');
  assert.equal(result[4].zero,true);
  assert.equal(result[6],'Dance!');
  assert.equal(result[8],'https://site/Dance');
});

test('event spans win over aliases after astral Unicode and before punctuation',()=>{
  for (const offset of [2,3]) {
    const result = parts('🎮 Dance!', [{...native,StartIndex:offset}],map);
    assert.equal(result[2].url,native.ImageUrl);
    assert.equal(result[3],'!');
  }
});

test('untrusted images and invalid spans preserve text',()=>{
  for (const url of ['https://cdn.7tv.app.evil.example/a','http://cdn.7tv.app/a','data:image/png,zzz','javascript:alert(1)']) {
    assert.equal(imageURL(url),undefined);
  }
  assert.deepEqual(parts('hello',[{...native,StartIndex:0}]),['hello']);
});

test('Kick tokens use only numeric emote IDs and only on Kick',()=>{
  const text = '[emote:123:Hey]';
  assert.equal(parts(text,[],null,'Kick')[0].url,'https://files.kick.com/emotes/123/fullsize');
  assert.equal(parts(text,[],null,'Twitch')[0],text);
  assert.equal(parts('[emote:../:X]',[],null,'Kick')[0],'[emote:../:X]');
});
