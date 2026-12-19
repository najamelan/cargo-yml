#![ doc = include_str!( "../README.md" )         ]
#![ forbid( unsafe_code                        ) ]
#![ allow ( clippy::suspicious_else_formatting ) ]

#![ warn
(
	anonymous_parameters          ,
	missing_copy_implementations  ,
	missing_debug_implementations ,
	missing_docs                  ,
	nonstandard_style             ,
	rust_2018_idioms              ,
	single_use_lifetimes          ,
	trivial_casts                 ,
	trivial_numeric_casts         ,
	unreachable_pub               ,
	unused_extern_crates          ,
	unused_qualifications         ,
	variant_size_differences      ,
)]

    mod error    ;
    mod generate ;
pub mod schema   ;
    mod staged   ;
    mod sync     ;

pub use
{
	error    :: { Error, Pos                           } ,
	generate :: { generate, Generated, Warning, HEADER } ,
	staged   :: { check_staged                         } ,
	sync     :: { crate_dir, diff, run, Mode, Note     } ,
};


mod import
{
	pub(crate) use
	{
		saphyr_parser :: { Event, Marker, Parser, ScalarStyle                                                         } ,
		std           :: { collections::{ BTreeSet, HashSet }, fmt, fs, io, path::{ Path, PathBuf }, process::Command } ,
		toml_edit     :: { Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value                         } ,
	};
}
