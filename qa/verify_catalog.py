"""Validate a bounded postfix engineering catalog without interpreting code."""
import json
import math
import operator
import re

BINARY = {'+':operator.add, '-':operator.sub, '*':operator.mul, '/':operator.truediv, '<':min, '>':max}
UNARY = {'ceil':math.ceil, 'floor':math.floor, 'sqrt':math.sqrt}


def require(ok):
    if not ok:
        raise ValueError('Invalid catalog, expression, bounds, or example')


def number(x):
    return type(x) in (int, float) and abs(x) <= 1e15 and math.isfinite(x)


def calculate(program, args):
    stack = []
    for token in program:
        if number(token):
            value = float(token)
        elif type(token) is not str:
            raise ValueError('Invalid instruction')
        elif token in args:
            value = float(args[token])
        elif token in BINARY and len(stack) >= 2:
            b, a = stack.pop(), stack.pop()
            require(token != '/' or b != 0)
            value = BINARY[token](a, b)
        elif token in UNARY and stack:
            value = UNARY[token](stack.pop())
        else:
            raise ValueError('Invalid operation or stack')
        require(math.isfinite(value))
        stack.append(float(value))
    require(len(stack) == 1)
    return stack[0]


def validate(tools):
    require(isinstance(tools,list) and 1 <= len(tools) <= 128)
    require(len(json.dumps(tools,indent=2)) < 99000)
    names = {'marco'}
    for tool in tools:
        require(set(tool) == {'name','description','inputs','program','tests'})
        name, inputs, program = tool['name'], tool['inputs'], tool['program']
        require(name not in names and re.fullmatch('[a-z][a-z0-9_]{2,47}',name))
        names.add(name)
        require(re.fullmatch(r'[A-Za-z0-9 ,.%()/_+*:=-]{20,220}',tool['description']))
        require(isinstance(inputs,dict) and 1 <= len(inputs) <= 8)
        require(isinstance(program,list) and 1 <= len(program) <= 64)
        for key, low in inputs.items():
            require(re.fullmatch('[a-z][a-z0-9_]{0,39}',key) and key not in UNARY)
            require(number(low) and key in program)
        require(3 <= len(tool['tests']) <= 5)
        cases = set()
        for args, expected in tool['tests']:
            require(isinstance(args,dict) and args.keys() == inputs.keys())
            require(all(number(x) and x >= inputs[k] for k,x in args.items()))
            cases.add(tuple(args[k] for k in inputs))
            require(number(expected) and math.isclose(calculate(program,args),expected,rel_tol=1e-8,abs_tol=1e-10))
        require(len(cases) == len(tool['tests']))
