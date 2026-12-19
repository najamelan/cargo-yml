//! `cargo yml`: generate Cargo.toml from Cargo.yml. See the readme.
//
#![ allow( clippy::suspicious_else_formatting ) ]

use
{
	cargo_yml :: { check_staged, crate_dir, run, Error, Mode, Note } ,
	std       :: { env, path::{ Path, PathBuf }, process::ExitCode } ,
};


const USAGE: &str = "\
Generate Cargo.toml from Cargo.yml.

Usage:
    cargo yml [OPTIONS]                   Regenerate every Cargo.toml older than its Cargo.yml
    cargo yml check [--staged] [OPTIONS]  Check that every Cargo.toml matches its Cargo.yml

Covers the crate, its workspace and its path dependencies, recursively.

Options:
        --staged                Check the files in the git index instead (for a pre-commit hook)
        --manifest-path <PATH>  The crate's Cargo.yml or Cargo.toml, instead of searching from here
    -q, --quiet                 Only print warnings and errors
    -h, --help                  Print this help
    -V, --version               Print the version
";


#[ derive( Debug, Default ) ]
//
struct Args
{
	check        : bool            ,
	staged       : bool            ,
	quiet        : bool            ,
	manifest_path: Option<PathBuf> ,
}


fn main() -> ExitCode
{
	match main_inner()
	{
		Ok( code ) => code,

		Err(e) =>
		{
			eprintln!( "error: {e}" );

			ExitCode::FAILURE
		}
	}
}



fn main_inner() -> Result<ExitCode, Error>
{
	let mut argv = env::args().skip(1).peekable();

	// Run by cargo as `cargo-yml yml …`.
	//
	if argv.peek().is_some_and( |a| a == "yml" ) { argv.next(); }

	let mut args = Args::default();


	while let Some(arg) = argv.next()
	{
		match arg.as_str()
		{
			"check"    => args.check = true  ,
			"--staged" => args.staged = true ,

			"-q"       |
			"--quiet" => args.quiet = true,

			"-h"      |
			"--help" =>
			{
				print!( "{USAGE}" );
				return Ok( ExitCode::SUCCESS );
			}

			"-V"         |
			"--version" =>
			{
				println!( "cargo-yml {}", env!("CARGO_PKG_VERSION") );
				return Ok( ExitCode::SUCCESS );
			}

			"--manifest-path" =>
			{
				let path = argv.next().ok_or_else( || Error::Usage( "--manifest-path needs a path".into() ) )?;

				args.manifest_path = Some( path.into() );
			}

			other => match other.strip_prefix( "--manifest-path=" )
			{
				Some( path ) => args.manifest_path = Some( path.into() )                                                  ,
				None         => return Err( Error::Usage(format!("unknown argument `{other}`, see `cargo yml --help`")) ) ,
			}
		}
	}


	if args.staged && !args.check
	{
		return Err( Error::Usage("--staged goes with `check`: `cargo yml check --staged`".into()) );
	}


	let cwd  = env::current_dir().map_err( |source| Error::Io { path: ".".into(), source } )?;
	let mode = if args.check { Mode::Check } else { Mode::Sync };


	let notes = match crate_dir( &cwd, args.manifest_path.as_deref() )
	{
		_ if args.staged => check_staged( &cwd )? ,
		Some(dir)        => run( &dir, mode )?    ,

		// Nothing to do: cargo reports a missing manifest itself.
		//
		None => return Ok( ExitCode::SUCCESS )
	};


	Ok(report( &notes, &cwd, args.quiet ))
}



/// Print the notes. Fails when a Cargo.toml doesn't match in `check`.
//
fn report( notes: &[Note], cwd: &Path, quiet: bool ) -> ExitCode
{
	let mut code = ExitCode::SUCCESS;


	for note in notes
	{
		match note
		{
			Note::Generated( toml ) => if !quiet { eprintln!( "  Generating {}", show(toml, cwd) ); },

			Note::Warning { file, warning } =>
			{
				eprintln!( "warning: {}:{}: {}", show(file, cwd), warning.pos, warning.msg );
			}

			Note::HandEdited { toml, diff } =>
			{
				eprintln!
				(
					"warning: {} was edited: it differs from what Cargo.yml generates, so it is left as it is.\n         \
					 Carry the change over to Cargo.yml. The next time Cargo.yml changes, Cargo.toml is regenerated.\n{diff}",
					show(toml, cwd),
				);
			}

			Note::Mismatch { toml, diff } =>
			{
				code = ExitCode::FAILURE;

				if diff.is_empty()
				{
					eprintln!( "error: {} is missing or not staged. Run `cargo yml`, then `git add` it.", show(toml, cwd) );
				}

				else
				{
					eprintln!
					(
						"error: {} doesn't match Cargo.yml. Run `cargo yml`, then `git add` it.\n{diff}",
						show(toml, cwd),
					);
				}
			}
		}
	}


	code
}



/// A path relative to the current directory when it's below it.
//
fn show( path: &Path, cwd: &Path ) -> String
{
	let cwd = cwd.canonicalize().unwrap_or_else( |_| cwd.to_path_buf() );

	path.strip_prefix( &cwd ).unwrap_or( path ).display().to_string()
}
