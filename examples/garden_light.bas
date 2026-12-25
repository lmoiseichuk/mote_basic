' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Garden light: on at dusk for four hours, dimmed, and bright while somebody walks by.
'
' It counts the visitors of a night and reports them at dawn. With a weak battery it stays darker.
'
' Try it: tools/linux64/mote run examples/garden_light.bas adc.read.6=200 adc.read.1=2400 pin.read.D2=0,0,1 --seconds 5

'$names: 'names.txt'
const light = 6, battery = 1    ' ADC channels
const dimmer = 0                ' an analogue output
const motion = &hD2             ' a motion sensor: 1 while somebody moves

const dusk = 250, dawn = 400    ' far enough from each other that a cloud changes nothing
const evening = 14400           ' seconds, and so is the next one
const bright.time = 45
const weak = 1950               ' the battery
const dimmed = 5, full = 16     ' steps of the curve

declare sub fade (wanted)
dim shared curve(full)
for i = 0 to full
  read curve(i)
next

do
  ' Three quarters of the old value and a quarter of the new one: a car's headlights are not the dawn.
  l = (l * 3 + adc.read(light)) \ 4

  if night = 0 and l < dusk then
    night = 1
    lit = evening
    radio.send "dusk", l
  elseif night = 1 and l > dawn then
    night = 0
    lit = 0
    radio.send "dawn", visitors
    visitors = 0
  end if

  if night then
    if pin.read(motion) then
      if bright = 0 then visitors = visitors + 1
      bright = bright.time
    end if

    wanted = 0
    if lit > 0 then
      lit = lit - 1
      wanted = dimmed
    end if
    if bright > 0 then
      bright = bright - 1
      wanted = full
    end if
    if adc.read(battery) < weak then wanted = wanted \ 2
    call fade(wanted)

    ' The analogue output stops while the chip sleeps.
    if wanted > 0 then time.pause 1000 else sleep 1
  else
    call fade(0)
    sleep 60
  end if
loop

' How bright each step is. The eye sees small differences better in the dark, so the first steps are small.
data 0, 3, 12, 30, 60, 107, 173, 262, 377, 521, 697, 909, 1159, 1450, 1786, 2170, 4095

' Step by step to the wanted brightness.
sub fade (wanted)
  static level
  do while level <> wanted
    level = level + sgn(wanted - level)
    dac.write dimmer, curve(level)
    time.pause 40
  loop
end sub
