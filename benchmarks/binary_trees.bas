' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
' After binary_trees.wren, Copyright (c) 2013-2021 Robert Nystrom and Wren Contributors under MIT License
'
' Building trees and walking through them.
'
' In Wren every node of a tree is an object, and a collector finds the ones that nobody needs any more. BASIC has
' neither: here a node is a number, its values stand in three arrays, and a tree is given back by setting `used` to
' what it was before. A chip with less memory builds smaller trees, see README.md for `max.depth` and `nodes`.
'
' Try it: tools/linux64/mote run benchmarks/binary_trees.bas --memory 30000

const max.depth = 9
const nodes = 2047              ' of the largest tree: 2 to the power of (max.depth + 2), less 1
const min.depth = 4
const stretch.depth = max.depth + 1

declare function tree (item, depth)
declare function check (node)
dim shared items(1 to nodes), left(1 to nodes), right(1 to nodes), used

print "stretch tree of depth"; stretch.depth; "check:"; check(tree(0, stretch.depth))
used = 0

long.lived = tree(0, max.depth)
kept = used

iterations = 1
for d = 1 to max.depth
  iterations = iterations * 2
next

for depth = min.depth to max.depth step 2
  sum = 0
  for i = 1 to iterations
    sum = sum + check(tree(i, depth))
    used = kept
    sum = sum + check(tree(-i, depth))
    used = kept
  next
  print iterations * 2; "trees of depth"; depth; "check:"; sum
  iterations = iterations \ 4
next

print "long lived tree of depth"; max.depth; "check:"; check(long.lived)

function tree (item, depth)
  used = used + 1
  node = used
  items(node) = item
  left(node) = 0
  if depth > 0 then
    left(node) = tree(item * 2 - 1, depth - 1)
    right(node) = tree(item * 2, depth - 1)
  end if
  tree = node
end function

function check (node)
  if left(node) = 0 then
    check = items(node)
  else
    check = items(node) + check(left(node)) - check(right(node))
  end if
end function
