//! Cargo.yml text in, Cargo.toml text out.
//!
//! The YAML parser hands out events one at a time. Every scalar is typed as it arrives, from its
//! place in the manifest ([`schema::kind`]), and the TOML document is built from the bottom up: a
//! table or array is put together when its end arrives.
//!
//! The layout of the output follows the layout of Cargo.yml:
//!
//! - a flow mapping `{ … }` becomes an inline table, a block mapping a `[section]`;
//! - a flow sequence `[ … ]` becomes an array on one line, a block sequence an array with an item per
//!   line, or `[[array.of.tables]]` when every item is a block mapping.
//
use crate::{ import::*, schema::{ self, Kind, ITEM }, Error, Pos };


/// The first line of every generated Cargo.toml.
//
pub const HEADER: &str =

	"# Generated from Cargo.yml by the cargo-yml plugin. Do not edit by hand: change Cargo.yml instead.\n";


/// Indentation of the items of an array on several lines: a tab, like the rest of the code (smart tabs:
/// tabs to indent, spaces to align).
//
const INDENT: &str = "\t";


/// Something worth telling the user that doesn't stop the conversion.
//
#[ derive( Debug, Clone, PartialEq, Eq ) ]
//
pub struct Warning
{
	/// Where in Cargo.yml.
	//
	pub pos: Pos,

	/// What to tell.
	//
	pub msg: String,
}


/// The result of [`generate`].
//
#[ derive( Debug ) ]
//
pub struct Generated
{
	/// The text of Cargo.toml.
	//
	pub toml: String,

	/// Things worth telling the user.
	//
	pub warnings: Vec<Warning>,
}



/// Convert the text of a Cargo.yml to the text of a Cargo.toml.
//
pub fn generate( yaml: &str ) -> Result<Generated, Error>
{
	let mut conv = Converter
	{
		chars   : yaml.chars().collect() ,
		frames  : Vec::new()             ,
		root    : None                   ,
		docs    : 0                      ,
		warnings: Vec::new()             ,
	};


	for event in Parser::new_from_str( yaml )
	{
		let (event, span) = event.map_err( |e| Error::yaml( Pos::from_marker(*e.marker()), e.info() ) )?;

		conv.event( event, span.start )?;
	}


	let Some( root ) = conv.root

	else
	{
		return Err( Error::yaml(Pos { line: 1, col: 1 }, "Cargo.yml is empty") );
	};


	let mut doc = DocumentMut::new();

	*doc.as_table_mut() = root;

	Ok( Generated
	{
		toml    : format!( "{HEADER}\n{doc}" ) ,
		warnings: conv.warnings                ,
	})
}



/// A table or array as it comes out of the YAML, before it gets a place in the TOML document.
//
enum Built
{
	Value ( Value         ) ,
	Table ( Table         ) ,
	Tables( ArrayOfTables ) ,
}



impl Built
{
	/// For a place that only takes values: inside an inline table or an array.
	//
	fn into_value( self ) -> Value
	{
		match self
		{
			Self::Value(v)  => v                                           ,
			Self::Table(t)  => Value::InlineTable( t.into_inline_table() ) ,
			Self::Tables(a) => Value::Array      ( a.into_array()        ) ,
		}
	}


	fn into_item( self ) -> Item
	{
		match self
		{
			Self::Value(v)  => Item::Value        (v) ,
			Self::Table(t)  => Item::Table        (t) ,
			Self::Tables(a) => Item::ArrayOfTables(a) ,
		}
	}
}



struct Key
{
	text: String ,
	pos : Pos    ,
}



enum Frame
{
	Map
	{
		flow   : bool,
		entries: Vec<(Key, Built)>,

		/// The key whose value is being read. `None` while reading a key.
		//
		key: Option<Key>,
	},
	Seq
	{
		flow: bool, items: Vec<Built>
	},
}



struct Converter
{
	/// To tell flow from block collections: a flow collection starts at `{` or `[`.
	//
	chars   : Vec   < char  > ,
	frames  : Vec   < Frame > ,
	root    : Option< Table > ,
	docs    : usize           ,
	warnings: Vec<Warning>    ,
}



impl Converter
{
	fn event( &mut self, event: Event<'_>, start: Marker ) -> Result<(), Error>
	{
		let pos = Pos::from_marker( start );


		match event
		{
			Event::DocumentStart(_) =>
			{
				self.docs += 1;

				if self.docs > 1
				{
					return Err( Error::yaml(pos, "Cargo.yml must hold one YAML document, not several") );
				}
			}

			Event::Alias(_) => return Err( Error::yaml(pos, "aliases (`*name`) are not supported") ),

			Event::Scalar( text, style, anchor, tag ) =>
			{
				Self::plain_yaml( pos, anchor, tag.is_some() )?;


				if let Some( Frame::Map { key: key @ None, .. } ) = self.frames.last_mut()
				{
					*key = Some( Key { text: text.into_owned(), pos } );
					return Ok(());
				}


				if self.frames.is_empty()
				{
					return Err( Error::yaml(pos, "Cargo.yml must be a mapping of keys to values") );
				}


				let built = self.scalar( &text, style, pos )?;

				self.add( built )?;
			}

			Event::MappingStart ( anchor, ref tag )  |
			Event::SequenceStart( anchor, ref tag ) =>
			{
				Self::plain_yaml( pos, anchor, tag.is_some() )?;


				if let Some( Frame::Map { key: None, .. } ) = self.frames.last()
				{
					return Err( Error::yaml(pos, "keys must be plain text, not a mapping or a sequence") );
				}


				let first  = self.chars.get( start.index() ).copied();
				let is_map = matches!( event, Event::MappingStart(..) );

				self.frames.push
				(
					if is_map
					{
						Frame::Map
						{
							flow   : first == Some('{') ,
							entries: Vec::new()         ,
							key    : None               ,
						}
					}

					else
					{
						Frame::Seq
						{
							flow : first == Some('[') ,
							items: Vec::new()         ,
						}
					}
				);
			}

			Event::MappingEnd   |
			Event::SequenceEnd =>
			{
				let frame = self.frames.pop().expect( "the parser balances start and end events" );
				let root  = self.frames.is_empty();


				let built = match frame
				{
					Frame::Map { entries, .. } if root => Built::Table( Self::block_table(entries, false) ),

					Frame::Map { flow: true, entries, .. } =>
					{
						Built::Value( Value::InlineTable(Self::inline_table(entries)) )
					}

					Frame::Map { flow: false, entries, .. } => Built::Table( Self::block_table(entries, true) ) ,
					Frame::Seq { flow       , items       } => Self::array( flow, items )                       ,
				};


				if root
				{
					match built
					{
						Built::Table(t) => self.root = Some(t)                                                             ,
						_               => return Err( Error::yaml(pos, "Cargo.yml must be a mapping of keys to values") ) ,
					}
				}

				else
				{
					self.add( built )?;
				}
			}

			Event::StreamStart  |
			Event::StreamEnd    |
			Event::DocumentEnd  |
			Event::Nothing     => {}
		}


		Ok(())
	}



	/// Refuse YAML features we don't support.
	//
	fn plain_yaml( pos: Pos, anchor: usize, tagged: bool ) -> Result<(), Error>
	{
		if anchor != 0
		{
			return Err( Error::yaml(pos, "anchors (`&name`) are not supported") );
		}


		if tagged
		{
			return Err( Error::yaml(pos, "tags (`!!str`, …) are not supported: quote the value instead") );
		}


		Ok(())
	}



	/// The place of the current value: the keys from the top down, [`ITEM`] for an item of a sequence.
	//
	fn path( &self ) -> Vec<&str>
	{
		self

			.frames
			.iter()
			.filter_map( |f| match f
			{
				Frame::Map { key, .. } => key.as_ref().map( |k| k.text.as_str() ) ,
				Frame::Seq { ..      } => Some( ITEM )                            ,
			})
			.collect()
	}



	/// Put a finished value in the collection being read.
	//
	fn add( &mut self, built: Built ) -> Result<(), Error>
	{
		match self.frames.last_mut()
		{
			Some( Frame::Map { entries, key, .. } ) =>
			{
				let key = key.take().expect( "a value in a mapping follows its key" );


				if entries.iter().any( |(k, _)| k.text == key.text )
				{
					return Err( Error::yaml(key.pos, format!("duplicate key `{}`", key.text)) );
				}


				entries.push( (key, built) );
			}

			Some( Frame::Seq { items, .. } ) => items.push( built )       ,
			None => unreachable!( "only the root mapping has no parent" ) ,
		}


		Ok(())
	}



	fn scalar( &mut self, text: &str, style: ScalarStyle, pos: Pos ) -> Result<Built, Error>
	{
		// Quoted and block scalars are strings, whatever the schema says.
		//
		if style != ScalarStyle::Plain
		{
			return Ok( Built::Value(text.into()) );
		}


		let kind = schema::kind( &self.path() );


		if is_null( text )
		{
			return match kind
			{
				Kind::Table => Ok( Built::Table(Table::new()              ) ) ,
				Kind::List  => Ok( Built::Value(Value::Array(Array::new())) ) ,

				_ =>
				{
					Err( Error::yaml
					(
						pos,
						format!("`{}` has no value. For an empty string, write ''", self.path().join(".")),
					))
				}
			};
		}


		let value = match kind
		{
			Kind::Str       => text.into()                                                       ,
			Kind::Bool      => bool( text ) .map( Value::from ).unwrap_or_else( || text.into() ) ,
			Kind::Int       => int( text )  .map( Value::from ).unwrap_or_else( || text.into() ) ,
			Kind::StrOrBool => bool( text ) .map( Value::from ).unwrap_or_else( || text.into() ) ,
			Kind::IntOrStr  => int( text )  .map( Value::from ).unwrap_or_else( || text.into() ) ,

			Kind::BoolIntOrStr =>
			{
				bool( text )

					.map( Value::from )
					.or_else( || int( text ).map( Value::from ) )
					.unwrap_or_else( || text.into() )
			}

			Kind::Table  |
			Kind::List   |
			Kind::Any   => self.core( text, pos )
		};


		Ok( Built::Value(value) )
	}



	/// The YAML 1.2 core schema, for places the schema doesn't know.
	//
	fn core( &mut self, text: &str, pos: Pos ) -> Value
	{
		if let Some(b) = bool( text ) { return b.into(); }


		if is_int( text )
		{
			if let Some(i) = int( text ) { return i.into(); }

			self.warn
			(
				pos,
				format!("`{}`: `{text}` doesn't fit in a 64 bit integer, kept as a string", self.path().join(".")),
			);

			return text.into();
		}


		if let Some(f) = float( text )
		{
			self.warn
			(
				pos,
				format!
				(
					"`{}`: `{text}` is read as a decimal number. Quote it if it's meant as text, eg. a version",
					self.path().join("."),
				),
			);

			return f.into();
		}


		text.into()
	}



	fn warn( &mut self, pos: Pos, msg: String )
	{
		self.warnings.push( Warning { pos, msg } );
	}



	/// A block mapping: a `[section]`. Implicit (no header of its own) when it only holds tables, so
	/// that `package: metadata: docs: rs:` gives one `[package.metadata.docs.rs]`. Not at the root, nor
	/// for an item of an array of tables, which needs its `[[header]]`.
	//
	fn block_table( entries: Vec<(Key, Built)>, may_be_implicit: bool ) -> Table
	{
		let mut table       = Table::new();
		let     only_tables =    !entries.is_empty()
		                  &&  entries.iter().all( |(_, b)| !matches!( b, Built::Value(_) ) );


		for (key, built) in entries
		{
			table.insert( &key.text, built.into_item() );
		}


		table.set_implicit( may_be_implicit && only_tables );
		table
	}



	fn inline_table( entries: Vec<(Key, Built)> ) -> InlineTable
	{
		let mut table = InlineTable::new();


		for (key, built) in entries
		{
			table.insert( &key.text, built.into_value() );
		}


		table
	}



	fn array( flow: bool, items: Vec<Built> ) -> Built
	{
		// `bin:` / `- name: …` → `[[bin]]`
		//
		if    !flow
		   && !items.is_empty()
		   &&  items.iter().all( |b| matches!( b, Built::Table(_) ) )
		{
			let mut tables = ArrayOfTables::new();


			for built in items
			{
				if let Built::Table( mut t ) = built
				{
					t.set_implicit( false );
					tables.push(t);
				}
			}


			return Built::Tables( tables );
		}


		let mut array = Array::new();


		for built in items
		{
			array.push( built.into_value() );
		}


		if !flow
		{
			for value in array.iter_mut()
			{
				value.decor_mut().set_prefix( format!("\n{INDENT}") );
				value.decor_mut().set_suffix("");
			}


			array.set_trailing( "\n" );
			array.set_trailing_comma( true );
		}


		Built::Value( Value::Array(array) )
	}
}



fn is_null( text: &str ) -> bool
{
	matches!( text, "" | "~" | "null" | "Null" | "NULL" )
}



fn bool( text: &str ) -> Option<bool>
{
	match text
	{
		"true"  |
		"True"  |
		"TRUE" => Some( true ),

		"false"  |
		"False"  |
		"FALSE" => Some( false ),

		_ => None
	}
}



fn digits( text: &str, radix: u32 ) -> bool
{
	   !text.is_empty()
	&&  text.chars().all( |c| c.is_digit( radix ) )
}



/// `[-+]?[0-9]+`, `0o[0-7]+`, `0x[0-9a-fA-F]+`
//
fn is_int( text: &str ) -> bool
{
	if let Some(oct) = text.strip_prefix( "0o" )
	{
		return digits( oct, 8 );
	}


	if let Some(hex) = text.strip_prefix( "0x" )
	{
		return digits( hex, 16 );
	}


	digits( text.strip_prefix(['-', '+']).unwrap_or(text), 10 )
}



fn int( text: &str ) -> Option<i64>
{
	if !is_int( text ) { return None; }


	if let Some(oct) = text.strip_prefix( "0o" )
	{
		return i64::from_str_radix( oct, 8 ).ok();
	}


	if let Some(hex) = text.strip_prefix( "0x" )
	{
		return i64::from_str_radix( hex, 16 ).ok();
	}


	text.parse().ok()
}



/// `[-+]?(\.[0-9]+|[0-9]+(\.[0-9]*)?)([eE][-+]?[0-9]+)?`, `[-+]?\.(inf|Inf|INF)`, `\.(nan|NaN|NAN)`
//
fn float( text: &str ) -> Option<f64>
{
	let unsigned = text.strip_prefix( ['-', '+'] ).unwrap_or( text );
	let negative = text.starts_with('-');


	if matches!( unsigned, ".inf" | ".Inf" | ".INF" )
	{
		return Some( if negative { f64::NEG_INFINITY } else { f64::INFINITY } );
	}


	if matches!( text, ".nan" | ".NaN" | ".NAN" )
	{
		return Some( f64::NAN );
	}


	let (mantissa, exponent) = match unsigned.split_once( ['e', 'E'] )
	{
		Some( (m, e) ) => ( m       , Some(e) ) ,
		None           => ( unsigned, None    ) ,
	};


	let mantissa_ok = match mantissa.split_once('.')
	{
		Some( (i, f) ) =>
		{
			    (i.is_empty() || digits( i, 10 ))
			&&  (f.is_empty() || digits( f, 10 ))
			&& !(i.is_empty() && f.is_empty())
		}

		None => digits( mantissa, 10 )
	};


	let exponent_ok = exponent.is_none_or( |e| digits( e.strip_prefix(['-', '+']).unwrap_or(e), 10 ) );

	if mantissa_ok && exponent_ok { text.parse().ok() }
	else                          { None              }
}



#[ cfg( test ) ]
//
mod tests
{
	use super             :: *         ;
	use pretty_assertions :: assert_eq ;


	/// The generated text, without the header.
	//
	fn toml( yaml: &str ) -> String
	{
		let out = generate( yaml ).expect( "generate" );

		out.toml

			.strip_prefix( HEADER   )
			.expect      ( "header" )
			.trim_start  ()
			.to_string   ()
	}


	fn err( yaml: &str ) -> String
	{
		generate( yaml ).expect_err( "should fail" ).to_string()
	}


	// The values of §4 of DESIGN.md.
	//
	#[ test ]
	//
	fn version_decimal()
	{
		assert_eq!( toml("package:\n  version: 0.8\n"), "[package]\nversion = \"0.8\"\n" );
	}


	#[ test ]
	//
	fn version_lossy()
	{
		assert_eq!( toml("package:\n  version: 1.10\n"), "[package]\nversion = \"1.10\"\n" );
	}


	#[ test ]
	//
	fn version_int()
	{
		assert_eq!( toml("package:\n  version: 1\n"), "[package]\nversion = \"1\"\n" );
	}


	#[ test ]
	//
	fn edition()
	{
		assert_eq!( toml("package:\n  edition: 2024\n"), "[package]\nedition = \"2024\"\n" );
	}


	#[ test ]
	//
	fn rust_version()
	{
		assert_eq!( toml("package:\n  rust-version: 1.80\n"), "[package]\nrust-version = \"1.80\"\n" );
	}


	#[ test ]
	//
	fn dep_version()
	{
		assert_eq!( toml("dependencies:\n  a: 0.8\n"), "[dependencies]\na = \"0.8\"\n" );
	}


	#[ test ]
	//
	fn rev_zero()
	{
		assert_eq!
		(
			toml("dependencies:\n  a: { git: x, rev: 0123456 }\n")     ,
			"[dependencies]\na = { git = \"x\", rev = \"0123456\" }\n" ,
		);
	}


	#[ test ]
	//
	fn rev_exponent()
	{
		assert_eq!
		(
			toml("dependencies:\n  a: { git: x, rev: 5e10 }\n")     ,
			"[dependencies]\na = { git = \"x\", rev = \"5e10\" }\n" ,
		);
	}


	#[ test ]
	//
	fn opt_level_int()
	{
		assert_eq!( toml("profile:\n  dev:\n    opt-level: 3\n"), "[profile.dev]\nopt-level = 3\n" );
	}


	#[ test ]
	//
	fn opt_level_str()
	{
		assert_eq!( toml("profile:\n  dev:\n    opt-level: s\n"), "[profile.dev]\nopt-level = \"s\"\n" );
	}


	#[ test ]
	//
	fn lto_off()
	{
		assert_eq!( toml("profile:\n  dev:\n    lto: off\n"), "[profile.dev]\nlto = \"off\"\n" );
	}


	#[ test ]
	//
	fn lto_true()
	{
		assert_eq!( toml("profile:\n  dev:\n    lto: true\n"), "[profile.dev]\nlto = true\n" );
	}


	#[ test ]
	//
	fn debug_int()
	{
		assert_eq!( toml("profile:\n  dev:\n    debug: 1\n"), "[profile.dev]\ndebug = 1\n" );
	}


	#[ test ]
	//
	fn quoted_wins()
	{
		assert_eq!( toml("profile:\n  dev:\n    opt-level: '3'\n"), "[profile.dev]\nopt-level = \"3\"\n" );
	}


	#[ test ]
	//
	fn weak_feature()
	{
		assert_eq!( toml("features:\n  a: [ b?/c, dep:d ]\n"), "[features]\na = [\"b?/c\", \"dep:d\"]\n" );
	}


	#[ test ]
	//
	fn description()
	{
		assert_eq!( toml("package:\n  description: true\n"), "[package]\ndescription = \"true\"\n" );
	}


	#[ test ]
	//
	fn metadata_types()
	{
		assert_eq!
		(
			toml
			(
				"package:\n  metadata:\n    docs:\n      rs:\n        all-features: true\n        port: 3001\n        x: abc\n"
			),
			"[package.metadata.docs.rs]\nall-features = true\nport = 3001\nx = \"abc\"\n",
		);
	}


	#[ test ]
	//
	fn metadata_float_warns()
	{
		let out = generate( "package:\n  metadata:\n    v: 1.10\n" ).expect( "generate" );

		assert_eq!( out.warnings.len() , 1                       );
		assert_eq!( out.warnings[0].pos, Pos { line: 3, col: 8 } );
	}



	#[ test ]
	//
	fn layout()
	{
		let yaml = "\
package:
  name: a
  metadata:
    docs:
      rs:
        all-features: true
  version: 0.1.0

features:
  default: [ x ]
  x:

dependencies:
  serde: ^1
  tokio: { version: ^1, features: [ rt ], optional: true }
  big:
    version: ^2
    features:
      - one
      - two

example:
  - name: one
    required-features: [ x ]
  - name: two
";

		let want = "\
[package]
name = \"a\"
version = \"0.1.0\"

[package.metadata.docs.rs]
all-features = true

[features]
default = [\"x\"]
x = []

[dependencies]
serde = \"^1\"
tokio = { version = \"^1\", features = [\"rt\"], optional = true }

[dependencies.big]
version = \"^2\"
features = [
	\"one\",
	\"two\",
]

[[example]]
name = \"one\"
required-features = [\"x\"]

[[example]]
name = \"two\"
";

		assert_eq!( toml(yaml), want );
	}



	#[ test ]
	//
	fn target_key()
	{
		assert_eq!
		(
			toml("target:\n  'cfg(target_arch = \"wasm32\")':\n    dependencies:\n      a: ^1\n") ,
			"[target.'cfg(target_arch = \"wasm32\")'.dependencies]\na = \"^1\"\n"                 ,
		);
	}


	#[ test ]
	//
	fn empty_section()
	{
		assert_eq!( toml("package:\n  name: a\nfeatures:\n"), "[package]\nname = \"a\"\n\n[features]\n" );
	}


	#[ test ]
	//
	fn header()
	{
		assert!
		(
			generate("package:\n  name: a\n")
				.expect("generate")
				.toml
				.starts_with(HEADER)
		);
	}


	#[ test ]
	//
	fn no_value()
	{
		assert!( err("package:\n  name:\n").starts_with("2:") );
	}


	#[ test ]
	//
	fn duplicate()
	{
		assert!( err("package:\n  name: a\n  name: b\n").contains("duplicate key `name`") );
	}


	#[ test ]
	//
	fn alias()
	{
		assert!( err("a: &x b\nc: *x\n").contains("anchors") );
	}


	#[ test ]
	//
	fn tag()
	{
		assert!( err("a: !!str 1\n").contains("tags") );
	}


	#[ test ]
	//
	fn scalar_root()
	{
		assert!( err("abc\n").contains("mapping") );
	}


	#[ test ]
	//
	fn empty()
	{
		assert!( err("").contains("empty") );
	}


	#[ test ]
	//
	fn two_docs()
	{
		assert!( err("a: 1\n---\nb: 2\n").contains("one YAML document") );
	}


	#[ test ]
	//
	fn syntax()
	{
		assert!
		(
			   err( "a: [ b\n" ).starts_with( "2:" )
			|| err( "a: [ b\n" ).starts_with( "1:" )
		);
	}


	#[ test ]
	//
	fn floats()
	{
		assert_eq!( float("1.10" ), Some(1.1 ) );
		assert_eq!( float(".5"   ), Some(0.5 ) );
		assert_eq!( float("1."   ), Some(1.0 ) );
		assert_eq!( float("5e10" ), Some(5e10) );
		assert_eq!( float("1.2.3"), None       );
		assert_eq!( float("."    ), None       );
		assert_eq!( float("e5"   ), None       );
		assert_eq!( float("^1.2" ), None       );
	}


	#[ test ]
	//
	fn ints()
	{
		assert_eq!( int("0123" ), Some(123) );
		assert_eq!( int("-5"   ), Some(-5 ) );
		assert_eq!( int("0x1f" ), Some(31 ) );
		assert_eq!( int("0o17" ), Some(15 ) );
		assert_eq!( int("0x-1" ), None      );
		assert_eq!( int("1_000"), None      );
	}
}
