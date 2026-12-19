//! What type Cargo expects at each place in the manifest.
//!
//! This only decides how a *plain* YAML scalar is read. It doesn't validate the manifest: cargo does
//! that. Keys we don't know get [`Kind::Any`], which reads scalars like YAML 1.2 does.
//!
//! Source: the types cargo reads a manifest into, `cargo-util-schemas` (`src/manifest/mod.rs`).
/// The type expected at a place in the manifest.
//
#[ derive( Debug, Clone, Copy, PartialEq, Eq ) ]
//
pub enum Kind
{
	/// A string: a plain scalar is taken as written.
	//
	Str,

	/// `true` or `false`.
	//
	Bool,

	/// An integer.
	//
	Int,

	/// `true` / `false` are a bool, anything else a string (`lto`, `strip`, `readme`, `publish`, …).
	//
	StrOrBool,

	/// An integer when it is one, otherwise a string (`opt-level`).
	//
	IntOrStr,

	/// A bool, an integer or a string (`debug`).
	//
	BoolIntOrStr,

	/// A table. An empty value becomes an empty table.
	//
	Table,

	/// An array. An empty value becomes an empty array.
	//
	List,

	/// Free-form or unknown: scalars are read with the YAML 1.2 core schema.
	//
	Any,
}


use Kind::*;


/// A sequence item in a path.
//
pub const ITEM: &str = "[]";


/// The kind of value at `path`: the keys from the top of the manifest down, with [`ITEM`] for an item
/// of a sequence.
//
pub fn kind( path: &[&str] ) -> Kind
{
	match path
	{
		[]                       => Table                                         ,
		["cargo-features"]       => List                                          ,
		["cargo-features", ITEM] => Str                                           ,
		[ "package" | "project", rest @ .. ] => package( rest, true )             ,
		[ "badges"             , rest @ .. ] => badges  ( rest )                  ,
		[ "features"           , rest @ .. ] => features( rest )                  ,
		[ "lib"                , rest @ .. ] => target  ( rest )                  ,
		["bin" | "example" | "test" | "bench"]                  => List           ,
		["bin" | "example" | "test" | "bench", ITEM, rest @ ..] => target( rest ) ,

		[
			"dependencies" | "dev-dependencies" | "dev_dependencies" | "build-dependencies" | "build_dependencies",
			rest @ ..,
		] => dependencies( rest ),

		["target"]     |
		["target", _] => Table,

		[
			"target",
			_,
			"dependencies" | "dev-dependencies" | "dev_dependencies" | "build-dependencies" | "build_dependencies",
			rest @ ..,
		] => dependencies( rest ),

		["lints", rest @ ..]      => lints( rest, true )  ,
		["hints"]                 => Table                ,
		["workspace", rest @ ..]  => workspace( rest )    ,
		["profile"]               => Table                ,
		["profile", _, rest @ ..] => profile( rest )      ,
		["patch"]                 => Table                ,
		["patch", _, rest @ ..]   => dependencies( rest ) ,
		["replace", rest @ ..]    => dependencies( rest ) ,
		_                         => Any                  ,
	}
}



/// `[package]`, and `[workspace.package]` when `inherit` is false.
//
fn package( path: &[&str], inherit: bool ) -> Kind
{
	match path
	{
		[] => Table,

		[
			"name" | "version" | "edition" | "rust-version" | "description" | "homepage" | "documentation" | "license"
			| "license-file" | "repository" | "links" | "default-run" | "resolver" | "workspace" | "default-target"
			| "forced-target" | "metabuild",
		] => Str,

		["authors" | "keywords" | "categories" | "exclude" | "include"] => List,

		[
			"authors" | "keywords" | "categories" | "exclude" | "include" | "publish" | "build" | "metabuild",
			ITEM,
		] => Str,

		["readme" | "build" | "publish"] => StrOrBool                                                   ,
		["autolib" | "autobins" | "autoexamples" | "autotests" | "autobenches" | "im-a-teapot"] => Bool ,
		["metadata"]          => Table          ,
		["metadata", ..]      => Any            ,
		["badges", rest @ ..] => badges( rest ) ,

		// `edition = { workspace = true }`
		//
		[_, "workspace"] if inherit => Bool ,
		_ => Any                            ,
	}
}



fn badges( path: &[&str] ) -> Kind
{
	match path
	{
		[]   |
		[_] => Table,

		[_, _] => Str ,
		_      => Any ,
	}
}



fn features( path: &[&str] ) -> Kind
{
	match path
	{
		[]             => Table ,
		[_]            => List  ,
		[_, ITEM]      => Str   ,
		[_, "enables"] => List  ,

		[ _, "enables", ITEM ]  |
		[ _, "doc"           ] => Str,

		_ => Any
	}
}



/// `[lib]`, `[[bin]]`, `[[example]]`, `[[test]]`, `[[bench]]`.
//
fn target( path: &[&str] ) -> Kind
{
	match path
	{
		[] => Table                                                       ,
		["name" | "path" | "filename" | "edition"]                => Str  ,
		["crate-type" | "crate_type" | "required-features"]       => List ,
		["crate-type" | "crate_type" | "required-features", ITEM] => Str  ,
		["test" | "doctest" | "bench" | "doc" | "doc-scrape-examples" | "proc-macro" | "proc_macro" | "harness"] => Bool,
		_ => Any
	}
}



/// A table of dependencies: `path` starts at the name of a dependency.
//
fn dependencies( path: &[&str] ) -> Kind
{
	match path
	{
		[] => Table,

		// `serde: ^1`
		//
		[_] => Str,

		[
			_,

			"version" | "registry" | "registry-index" | "path" | "base" | "git" | "branch" | "tag" | "rev" | "package"
			| "target" | "artifact",
		] => Str,

		[ _, "features"                    ] => List ,
		[ _, "features" | "artifact", ITEM ] => Str  ,

		[
			_,
			"optional" | "default-features" | "default_features" | "public" | "lib" | "workspace",
		] => Bool,

		_ => Any
	}
}



/// `[lints]` (`inherit`) and `[workspace.lints]`.
//
fn lints( path: &[&str], inherit: bool ) -> Kind
{
	match path
	{
		["workspace"] if inherit => Bool,

		[]   |
		[_] => Table,

		[ _, _             ] => Str ,
		[ _, _, "level"    ] => Str ,
		[ _, _, "priority" ] => Int ,
		_                    => Any ,
	}
}



fn workspace( path: &[&str] ) -> Kind
{
	match path
	{
		[] => Table                                               ,
		["members" | "exclude" | "default-members"]       => List ,
		["members" | "exclude" | "default-members", ITEM] => Str  ,
		["resolver"]                => Str                        ,
		["package", rest @ ..]      => package( rest, false )     ,
		["dependencies", rest @ ..] => dependencies( rest )       ,
		["lints", rest @ ..]        => lints( rest, false )       ,
		["metadata"]                => Table                      ,
		_ => Any                                                  ,
	}
}



/// `[profile.<name>]`, also `package.<spec>` and `build-override` inside it.
//
fn profile( mut path: &[&str] ) -> Kind
{
	loop
	{
		match path
		{
			[ "package"       , _        , rest @ .. ] => path = rest ,
			[ "build-override", rest @ ..            ] => path = rest ,
			_ => break                                                ,
		}
	}


	match path
	{
		[]           |
		["package"] => Table,

		["opt-level"]                    => IntOrStr                                                      ,
		["debug"]                        => BoolIntOrStr                                                  ,
		["lto" | "strip" | "trim-paths"] => StrOrBool                                                     ,
		["codegen-units"]                => Int                                                           ,
		["debug-assertions" | "rpath" | "overflow-checks" | "incremental" | "hint-mostly-unused"] => Bool ,
		["codegen-backend" | "split-debuginfo" | "panic" | "dir-name" | "inherits"]               => Str  ,
		["rustflags"]                      => List                                                        ,
		["rustflags" | "trim-paths", ITEM] => Str                                                         ,
		_ => Any
	}
}



#[ cfg( test ) ]
//
mod tests
{
	use super::*;


	#[ test ]
	//
	fn version()
	{
		assert_eq!( kind(&["package", "version"]), Str );
	}


	#[ test ]
	//
	fn inherit()
	{
		assert_eq!( kind(&["package", "edition", "workspace"]), Bool );
	}


	#[ test ]
	//
	fn pkg_ws_path()
	{
		assert_eq!( kind(&["package", "workspace"]), Str );
	}


	#[ test ]
	//
	fn ws_pkg()
	{
		assert_eq!( kind(&["workspace", "package", "edition", "workspace"]), Any );
	}


	#[ test ]
	//
	fn dep_simple()
	{
		assert_eq!( kind(&["dependencies", "serde"]), Str );
	}


	#[ test ]
	//
	fn dep_bool()
	{
		assert_eq!( kind(&["dev-dependencies", "serde", "optional"]), Bool );
	}


	#[ test ]
	//
	fn dep_feature()
	{
		assert_eq!( kind(&["dependencies", "serde", "features", ITEM]), Str );
	}


	#[ test ]
	//
	fn target_dep()
	{
		assert_eq!( kind(&["target", "cfg(unix)", "dependencies", "a", "version"]), Str );
	}


	#[ test ]
	//
	fn opt_level()
	{
		assert_eq!( kind(&["profile", "release", "opt-level"]), IntOrStr );
	}


	#[ test ]
	//
	fn prof_pkg()
	{
		assert_eq!( kind(&["profile", "dev", "package", "*", "opt-level"]), IntOrStr );
	}


	#[ test ]
	//
	fn build_ovr()
	{
		assert_eq!( kind(&["profile", "dev", "build-override", "debug"]), BoolIntOrStr );
	}


	#[ test ]
	//
	fn example()
	{
		assert_eq!( kind(&["example", ITEM, "required-features", ITEM]), Str );
	}


	#[ test ]
	//
	fn metadata()
	{
		assert_eq!( kind(&["package", "metadata", "docs", "rs", "all-features"]), Any );
	}


	#[ test ]
	//
	fn lint_prio()
	{
		assert_eq!( kind(&["lints", "clippy", "all", "priority"]), Int );
	}


	#[ test ]
	//
	fn features()
	{
		assert_eq!( kind(&["features"]), Table );
	}


	#[ test ]
	//
	fn feature()
	{
		assert_eq!( kind(&["features", "default"]), List );
	}


	#[ test ]
	//
	fn unknown()
	{
		assert_eq!( kind(&["package", "frobnicate"]), Any );
	}
}
