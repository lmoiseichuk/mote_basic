' Garden light: on at dusk for four hours, dimmed, and bright while somebody walks by.
'$names: 'names.txt'
const light = 6, motion = &hD2, dimmer = 0, battery = 1
const dusk = 250, dawn = 400, evening = 14400, bright.time = 45
declare sub fade (wanted)
dim shared curve(16)
for i = 0 to 16 : read curve(i) : next
do
  l = (l * 3 + adc.read(light)) \ 4
  if night = 0 and l < dusk then
    night = 1 : lit = evening
    radio.send "dusk", l
  elseif night = 1 and l > dawn then
    night = 0 : lit = 0
    radio.send "dawn", visitors
    visitors = 0
  end if
  if night then
    if pin.read(motion) then
      if bright = 0 then visitors = visitors + 1
      bright = bright.time
    end if
    wanted = 0
    if lit > 0 then lit = lit - 1 : wanted = 5
    if bright > 0 then bright = bright - 1 : wanted = 16
    if adc.read(battery) < 1950 then wanted = wanted \ 2
    call fade(wanted)
    if wanted > 0 then time.pause 1000 else sleep 1
  else
    call fade(0)
    sleep 60
  end if
loop
data 0, 3, 12, 30, 60, 107, 173, 262, 377, 521, 697, 909, 1159, 1450, 1786, 2170, 4095

sub fade (wanted)
  static level
  do while level <> wanted
    level = level + sgn(wanted - level)
    dac.write dimmer, curve(level)
    time.pause 40
  loop
end sub
