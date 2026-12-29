# A word of a rule of the proxy, quoted. Its language has two kinds of quotes,
# and nothing can stand for a backtick between backticks.
{ lib }: value: if lib.hasInfix "`" value then builtins.toJSON value else "`${value}`"
