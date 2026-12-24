use super::{McpServer, ToolRouter};
use rmcp::{
    ErrorData,
    handler::server::router::tool::ToolRoute,
    model::{CallToolResult, ContentBlock, Tool},
};
use serde_json::{Value, json};

// Closed postfix instruction set. Compilation and schema creation happen once at startup.
#[derive(Clone, Copy)]
enum Op {
    Input(usize),
    Constant(f64),
    Binary(char),
    Ceil,
    Floor,
    Sqrt,
}
fn evaluate(program: &[Op], args: &[f64]) -> Option<f64> {
    let mut stack = [0.0_f64; 64];
    let mut n = 0;
    for op in program {
        let result = match *op {
            Op::Input(i) => *args.get(i)?,
            Op::Constant(x) => x,
            Op::Binary(c) if n >= 2 => {
                n -= 2;
                let (a, b) = (stack[n], stack[n + 1]);
                match c {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    '<' => a.min(b),
                    '>' => a.max(b),
                    _ => return None,
                }
            }
            Op::Ceil if n > 0 => {
                n -= 1;
                stack[n].ceil()
            }
            Op::Floor if n > 0 => {
                n -= 1;
                stack[n].floor()
            }
            Op::Sqrt if n > 0 => {
                n -= 1;
                stack[n].sqrt()
            }
            _ => return None,
        };
        if !result.is_finite() {
            return None;
        }
        *stack.get_mut(n)? = result;
        n += 1;
    }
    (n == 1).then_some(stack[0])
}
pub(super) fn router() -> ToolRouter<McpServer> {
    let mut router = McpServer::marco_router();
    let raw =
        std::env::var("MCP_CATALOG").unwrap_or_else(|_| include_str!("catalog.json").to_owned());
    assert!(raw.len() <= 100_000);
    let specs: Vec<Value> = serde_json::from_str(&raw).expect("invalid tool catalog");
    assert!(!specs.is_empty() && specs.len() <= 128);
    for spec in specs {
        let name = spec["name"].as_str().unwrap().to_owned();
        let desc = spec["description"].as_str().unwrap().to_owned();
        let mut properties = json!({});
        let mut keys = Vec::new();
        let mut minima = Vec::new();
        for (key, min) in spec["inputs"].as_object().unwrap() {
            keys.push(key.clone());
            minima.push(min.as_f64().unwrap());
            properties[key] = json!({"type":"number","minimum":min,"maximum":1e15});
        }
        assert!((1..=8).contains(&keys.len()));
        let schema = json!({"type":"object","required":keys,"properties":properties,"additionalProperties":false});
        let attr = Tool::new(name, desc, schema.as_object().unwrap().clone());
        let program: Vec<_> = spec["program"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| {
                if let Some(n) = v.as_f64() {
                    return Op::Constant(n);
                }
                let s = v.as_str().unwrap();
                match s {
                    "+" | "-" | "*" | "/" | "<" | ">" => Op::Binary(s.chars().next().unwrap()),
                    "ceil" => Op::Ceil,
                    "floor" => Op::Floor,
                    "sqrt" => Op::Sqrt,
                    _ => Op::Input(
                        keys.iter()
                            .position(|k| k == s)
                            .expect("unknown instruction"),
                    ),
                }
            })
            .collect();
        assert!((1..=64).contains(&program.len()));
        router.add_route(ToolRoute::new_dyn(attr, move |ctx| {
            let value = ctx.arguments.and_then(|map| {
                if map.len() != keys.len() {
                    return None;
                }
                let mut args = [0.; 8];
                for (i, key) in keys.iter().enumerate() {
                    let x = map.get(key)?.as_f64()?;
                    if !(minima[i]..=1e15).contains(&x) {
                        return None;
                    }
                    args[i] = x;
                }
                evaluate(&program, &args)
            });
            Box::pin(async move {
                value
                    .map(|x| {
                        CallToolResult::success(vec![ContentBlock::text(x.to_string())]).into()
                    })
                    .ok_or_else(|| {
                        ErrorData::invalid_params(
                            "Check numeric inputs, bounds and formula domain",
                            None,
                        )
                    })
            })
        }));
    }
    router
}
